//! Windows keyboard I/O: low-level hook in, SendInput out. All Win32 calls live here.

use crate::engine::Msg;
use crate::expand::Out;
use crate::keys::Combo;
use crate::matcher::KeyEvent;
use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, SetWindowsHookExW,
    HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

/// Tag on every event we inject, so the hook skips our own output (v1's feedback loop)
/// while still seeing other injected input (AutoHotkey, E2E scripts).
const MAGIC: usize = 0x4B53_454E; // "KSEN"

static TX: OnceLock<Sender<Msg>> = OnceLock::new();

#[derive(Default)]
struct HookState {
    last_hwnd: isize,
    dead: Option<char>,
}

thread_local! {
    static STATE: RefCell<HookState> = RefCell::default();
}

/// Installs the hook on a dedicated thread. Hook callbacks only translate and forward;
/// all matching and injection happen on the engine thread so the hook never stalls input.
pub fn start_hook(tx: Sender<Msg>) {
    if TX.set(tx).is_err() {
        return; // already running
    }
    std::thread::spawn(|| unsafe {
        if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) {
            eprintln!("keysense: failed to install keyboard hook: {e}");
            return;
        }
        // Without it, clicking into another spot of the same window goes unnoticed and the
        // matcher keeps judging word boundaries from text that is no longer next to the caret.
        if let Err(e) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) {
            eprintln!("keysense: failed to install mouse hook: {e}");
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
    });
}

/// A click almost always moves the caret: forget what was typed, like the arrow keys do.
/// Runs for every mouse move too, so it only compares one number before passing on.
unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    if code == HC_ACTION as i32
        && matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        )
    {
        STATE.with_borrow_mut(|st| st.dead = None);
        if let Some(tx) = TX.get() {
            let _ = tx.send(Msg::Key(KeyEvent::Reset));
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    if code == HC_ACTION as i32 && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo != MAGIC {
            handle(kb);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn handle(kb: &KBDLLHOOKSTRUCT) {
    let Some(tx) = TX.get() else { return };
    let hwnd = unsafe { GetForegroundWindow() };
    STATE.with_borrow_mut(|st| {
        if hwnd.0 as isize != st.last_hwnd {
            st.last_hwnd = hwnd.0 as isize;
            st.dead = None;
            let _ = tx.send(Msg::Focus);
        }
        for ev in translate(kb, hwnd, st) {
            let _ = tx.send(Msg::Key(ev));
        }
    });
}

fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}

fn translate(kb: &KBDLLHOOKSTRUCT, hwnd: HWND, st: &mut HookState) -> Vec<KeyEvent> {
    let vk = VIRTUAL_KEY(kb.vkCode as u16);
    match vk {
        VK_BACK => {
            st.dead = None;
            return vec![KeyEvent::Backspace];
        }
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU
        | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK => return vec![],
        _ => {}
    }
    let (ctrl, alt) = (down(VK_CONTROL), down(VK_MENU));
    // Ctrl+X / Alt+X / Win+X are shortcuts; Ctrl+Alt together is AltGr and produces characters.
    if ctrl != alt || down(VK_LWIN) || down(VK_RWIN) {
        st.dead = None;
        return vec![KeyEvent::Reset];
    }

    let mut state = [0u8; 256];
    for k in [
        VK_SHIFT,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
    ] {
        if down(k) {
            state[k.0 as usize] = 0x80;
        }
    }
    // shortcut: GetKeyState reflects this thread's view of Caps Lock; verified OK in practice,
    // switch to AttachThreadInput if Caps Lock ever reads wrong.
    if unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0 {
        state[VK_CAPITAL.0 as usize] = 1;
    }
    let hkl = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None)) };
    let mut buf = [0u16; 8];
    // Flag 0x4: don't touch kernel keyboard state, so the app's own dead-key handling stays intact.
    let n = unsafe { ToUnicodeEx(kb.vkCode, kb.scanCode, &state, &mut buf, 0x4, Some(hkl)) };

    if n < 0 {
        let d = char::from_u32(buf[0] as u32);
        // Two dead keys in a row: Windows prints both.
        if let (Some(prev), Some(d)) = (st.dead.take(), d) {
            return vec![KeyEvent::Char(prev), KeyEvent::Char(d)];
        }
        st.dead = d;
        return vec![];
    }
    if n == 0 {
        st.dead = None;
        return vec![KeyEvent::Reset]; // arrows, Home/End, F-keys, Esc, Delete...
    }
    let chars: Vec<char> = String::from_utf16_lossy(&buf[..n as usize])
        .chars()
        .map(|c| if c == '\r' { '\n' } else { c })
        .collect();
    if chars
        .iter()
        .any(|&c| c.is_control() && c != '\n' && c != '\t')
    {
        st.dead = None;
        return vec![KeyEvent::Reset];
    }
    let chars = match st.dead.take() {
        Some(d) => compose_dead(d, chars),
        None => chars,
    };
    chars.into_iter().map(KeyEvent::Char).collect()
}

/// What a dead key followed by `next` produces on screen. Pure, so it is unit-tested.
fn compose_dead(dead: char, next: Vec<char>) -> Vec<char> {
    let [c] = next[..] else {
        return [vec![dead], next].concat();
    };
    if c == ' ' {
        return vec![dead];
    }
    // US-International maps ' + c to ç rather than the Unicode composition ć.
    if dead == '\'' && (c == 'c' || c == 'C') {
        return vec![if c == 'c' { 'ç' } else { 'Ç' }];
    }
    let mark = match dead {
        '´' | '\'' => '\u{301}',
        '`' => '\u{300}',
        '^' => '\u{302}',
        '~' => '\u{303}',
        '¨' | '"' => '\u{308}',
        _ => return vec![dead, c],
    };
    let mut it = [c, mark].into_iter().nfc();
    match (it.next(), it.next()) {
        (Some(x), None) => vec![x],
        _ => vec![dead, c],
    }
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MAGIC,
            },
        },
    }
}

fn tap(v: &mut Vec<INPUT>, vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) {
    v.push(key(vk, 0, flags));
    v.push(key(vk, 0, flags | KEYEVENTF_KEYUP));
}

/// Erases `erase` chars, types `text` layout-independently, then moves the caret `left` chars back.
/// Erases `erase` chars, types text and presses keys in order, then moves the caret `left` back.
pub fn send(erase: usize, outs: &[Out], left: usize) {
    let mut v = Vec::new();
    for _ in 0..erase {
        tap(&mut v, VK_BACK, KEYBD_EVENT_FLAGS(0));
    }
    let mut units = [0u16; 2];
    for o in outs {
        match o {
            Out::Key(combo) => push_combo(&mut v, combo),
            Out::Text(text) => {
                for ch in text.chars() {
                    match ch {
                        '\n' => tap(&mut v, VK_RETURN, KEYBD_EVENT_FLAGS(0)),
                        '\t' => tap(&mut v, VK_TAB, KEYBD_EVENT_FLAGS(0)),
                        '\r' => {}
                        c => {
                            for &u in c.encode_utf16(&mut units).iter() {
                                v.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE));
                                v.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                            }
                        }
                    }
                }
            }
        }
    }
    for _ in 0..left {
        tap(&mut v, VK_LEFT, KEYEVENTF_EXTENDEDKEY);
    }
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
}

fn push_combo(v: &mut Vec<INPUT>, c: &Combo) {
    let flags = if c.extended {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    for &m in &c.mods {
        v.push(key(VIRTUAL_KEY(m), 0, KEYBD_EVENT_FLAGS(0)));
    }
    tap(v, VIRTUAL_KEY(c.vk), flags);
    for &m in c.mods.iter().rev() {
        v.push(key(VIRTUAL_KEY(m), 0, KEYEVENTF_KEYUP));
    }
}

const CF_UNICODETEXT: u32 = 13;

/// Clipboard formats backed by GDI/metafile handles instead of global memory; Windows
/// re-synthesizes them from the memory formats we do keep (e.g. CF_BITMAP from CF_DIB).
const HANDLE_FORMATS: [u32; 8] = [2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E];

fn open_clipboard() -> bool {
    use windows::Win32::System::DataExchange::OpenClipboard;
    // Another app may hold the clipboard for a moment.
    (0..20).any(|_| {
        let ok = unsafe { OpenClipboard(None) }.is_ok();
        if !ok {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        ok
    })
}

/// Snapshot of every memory-backed clipboard format, so we can put it back untouched.
fn save_clipboard() -> Option<Vec<(u32, Vec<u8>)>> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EnumClipboardFormats, GetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    if !open_clipboard() {
        return None;
    }
    let mut saved = Vec::new();
    let mut fmt = 0;
    unsafe {
        loop {
            fmt = EnumClipboardFormats(fmt);
            if fmt == 0 {
                break;
            }
            if HANDLE_FORMATS.contains(&fmt) {
                continue;
            }
            let Ok(h) = GetClipboardData(fmt) else {
                continue;
            };
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u8;
            if p.is_null() {
                continue;
            }
            saved.push((fmt, std::slice::from_raw_parts(p, GlobalSize(g)).to_vec()));
            let _ = GlobalUnlock(g);
        }
        let _ = CloseClipboard();
    }
    Some(saved)
}

fn restore_clipboard(saved: &[(u32, Vec<u8>)]) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    if !open_clipboard() {
        return;
    }
    unsafe {
        let _ = EmptyClipboard();
        for (fmt, bytes) in saved {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
                continue;
            };
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() {
                continue;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(g);
            // On success the clipboard owns the memory.
            let _ = SetClipboardData(*fmt, Some(HANDLE(g.0)));
        }
        let _ = CloseClipboard();
    }
}

fn clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    if !open_clipboard() {
        return None;
    }
    let text = unsafe {
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(p, GlobalSize(g) / 2);
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            let s = String::from_utf16_lossy(&units[..end]);
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    };
    text
}

/// Text selected in the foreground app, via a Ctrl+C round-trip that leaves the user's
/// clipboard (text, images, files...) as it was. None when nothing is selected.
pub fn copy_selection() -> Option<String> {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    let saved = save_clipboard()?;
    let before = unsafe { GetClipboardSequenceNumber() };
    let mut v = Vec::new();
    push_combo(
        &mut v,
        &Combo {
            mods: vec![crate::keys::VK_CONTROL],
            vk: b'C' as u16,
            extended: false,
        },
    );
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
    // Apps copy asynchronously; the sequence number moves once they have. If it never
    // moves, nothing was selected and the clipboard is untouched.
    let start = std::time::Instant::now();
    while unsafe { GetClipboardSequenceNumber() } == before {
        if start.elapsed() > std::time::Duration::from_millis(400) {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_millis(20)); // let multi-format copies finish
    let text = clipboard_text();
    restore_clipboard(&saved);
    text.filter(|t| !t.is_empty())
}

/// The character Ctrl+Alt(+Shift)+`vk` types on the user's keyboard layout, if any.
/// On layouts with AltGr (ABNT2, US-International...) Ctrl+Alt+Q can be `/`, so binding
/// it as a hotkey would stop the user typing that character.
pub fn altgr_char(vk: u16, shift: bool) -> Option<char> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC};
    let mut state = [0u8; 256];
    for k in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        state[k.0 as usize] = 0x80;
    }
    if shift {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    // Check every installed layout: people switch (e.g. US and ABNT2) and a hotkey is global.
    let mut layouts = [HKL::default(); 32];
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) }.max(0) as usize;
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) };
    layouts[..count].iter().find_map(|&hkl| {
        let mut buf = [0u16; 8];
        let n = unsafe { ToUnicodeEx(vk as u32, scan, &state, &mut buf, 0x4, Some(hkl)) };
        let c = (n != 0).then(|| char::from_u32(buf[0] as u32)).flatten()?;
        (!c.is_control()).then_some(c)
    })
}

/// Opens a URL or document with its default app (browser, editor...).
pub fn open(target: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(target),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute reports success as a value greater than 32.
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "could not open `{target}` (error {})",
            r.0 as isize
        ))
    }
}

/// Hotkeys fire while Ctrl/Alt/Shift/Win are still held; typing then would send shortcuts
/// (Ctrl+A...) instead of text. Waits up to `max` for them to be released.
pub fn wait_modifiers_released(max: std::time::Duration) {
    let start = std::time::Instant::now();
    let held = || {
        [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(down)
    };
    while held() && start.elapsed() < max {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Executable names of programs with a visible window, for the exclusion picker.
pub fn running_apps() -> Vec<String> {
    use windows::core::BOOL;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongPtrW, GetWindowTextLengthW, IsWindowVisible, GWL_EXSTYLE,
        WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = &mut *(lparam.0 as *mut Vec<u32>);
        let tool = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if IsWindowVisible(hwnd).as_bool()
            && !tool
            && cloaked == 0
            && GetWindowTextLengthW(hwnd) > 0
        {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            pids.push(pid);
        }
        true.into()
    }

    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut pids as *mut _ as isize));
    }
    let me = std::process::id();
    let mut names: Vec<String> = pids
        .into_iter()
        .filter(|&p| p != me)
        .filter_map(exe_of)
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

pub fn foreground_pid() -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid
}

/// File name of the foreground window's executable, e.g. `notepad.exe`.
pub fn foreground_exe() -> Option<String> {
    exe_of(foreground_pid())
}

fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::compose_dead;

    #[test]
    fn dead_key_composition() {
        assert_eq!(compose_dead('´', vec!['a']), vec!['á']);
        assert_eq!(compose_dead('~', vec!['a']), vec!['ã']);
        assert_eq!(compose_dead('^', vec!['E']), vec!['Ê']);
        assert_eq!(compose_dead('~', vec!['n']), vec!['ñ']);
        assert_eq!(compose_dead('\'', vec!['c']), vec!['ç']);
        assert_eq!(compose_dead('´', vec![' ']), vec!['´']);
        assert_eq!(compose_dead('´', vec!['x']), vec!['´', 'x']);
    }
}

#[cfg(test)]
mod altgr_tests {
    use super::altgr_char;

    /// G has no AltGr character on US, US-International, ABNT2 or LA layouts.
    #[test]
    fn ctrl_alt_g_types_nothing() {
        assert_eq!(altgr_char(b'G' as u16, false), None);
    }
}

#[cfg(test)]
mod altgr_probe {
    /// Run with `cargo test altgr_probe -- --ignored --nocapture` to see this machine's AltGr map.
    #[test]
    #[ignore]
    fn print_altgr_map() {
        for k in b'A'..=b'Z' {
            if let Some(c) = super::altgr_char(k as u16, false) {
                println!("ctrl+alt+{} -> {c}", (k as char).to_ascii_lowercase());
            }
        }
    }
}
