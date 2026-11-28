//! Windows keyboard I/O: low-level hook in, SendInput out. All Win32 calls live here.

use crate::engine::Msg;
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
    HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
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
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
    });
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
pub fn send(erase: usize, text: &str, left: usize) {
    let mut v = Vec::new();
    for _ in 0..erase {
        tap(&mut v, VK_BACK, KEYBD_EVENT_FLAGS(0));
    }
    let mut units = [0u16; 2];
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
    for _ in 0..left {
        tap(&mut v, VK_LEFT, KEYEVENTF_EXTENDEDKEY);
    }
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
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
