"""End-to-end check against a running KeySense.

Opens a real Tk text box, types into it with *untagged* ``SendInput`` virtual-key events
(exactly what a physical keyboard produces), then asserts on what the box contains.
KeySense must already be running and must not be paused.
It drops a temporary pack with its own triggers into the config folder and removes it after.
The engine reacts to focus changes, so keep hands off the keyboard and mouse while it runs.

Run: ``uv run --no-project python app/e2e/expand_test.py``
"""

import ctypes
import ctypes.wintypes as wt
import os
import sys
import time
import tkinter as tk
from pathlib import Path

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.GetForegroundWindow.restype = wt.HWND
KEYUP = 0x0002
EXTENDED = 0x0001
SHIFT = 0x10
CTRL = 0x11
ALT = 0x12
F9 = 0x78
HOTKEY_CHORD = "<ctrl+alt+shift+F9>"
SELECTION_CASE = "<hello, select it, ctrl+alt+shift+F10>"
F10 = 0x79
HOME = 0x24
E2E_PACK = Path(os.environ["APPDATA"], "com.keysense.app", "packs", "zz-e2e.yml")
# Own triggers, so the run doesn't depend on (or clash with) the user's packs.
E2E_PACK_YAML = """name: E2E
snippets:
  - trigger: kz
    replace: good game
  - trigger: vz2
    replace: "line one\\nline two"
  - trigger: vz4
    replace: "español: á é í ó ú ñ Á É Í Ó Ú Ñ"
  - trigger: wq
    replace: by the way
    word: true
  - trigger: ;zsig
    replace: "Best regards,\\n"
  - trigger: kq
    replace: only here
    only_in: [python.exe]
  - trigger: kj
    replace: never
    only_in: [nope.exe]
hotkeys:
  - keys: ctrl+alt+shift+F9
    replace: hotkey works
  - keys: ctrl+alt+shift+F10
    replace: "{selection:upper}"
"""
F24 = 0x87


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wt.WORD),
        ("wScan", wt.WORD),
        ("dwFlags", wt.DWORD),
        ("time", wt.DWORD),
        ("dwExtraInfo", ctypes.c_size_t),
    ]


class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [("ki", KEYBDINPUT), ("_pad", ctypes.c_byte * 32)]

    _anonymous_ = ("u",)
    _fields_ = [("type", wt.DWORD), ("u", _U)]


def press(vk: int, up: bool = False) -> None:
    """Send one virtual-key down or up event through the real input pipeline."""
    # Without the extended flag, Home is numpad 7, where NumLock swallows Shift.
    flags = (KEYUP if up else 0) | (EXTENDED if vk == HOME else 0)
    inp = INPUT(type=1, ki=KEYBDINPUT(wVk=vk, dwFlags=flags))
    user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT))


def type_keys(text: str) -> None:
    """Type ASCII text key by key, resolving each char with the active keyboard layout."""
    for ch in text:
        vk_shift = user32.VkKeyScanW(ord(ch))
        vk, shift = vk_shift & 0xFF, vk_shift & 0x100
        if shift:
            press(SHIFT)
        press(vk)
        press(vk, up=True)
        if shift:
            press(SHIFT, up=True)
        time.sleep(0.03)


CASES = [
    ("kz", "good game"),  # instant by default: no space needed
    ("kz ", "good game "),
    ("xkzs ", "xkzs "),  # letter triggers only fire at a word start
    ("vz2 ", "line one\nline two "),  # newlines become Enter
    ("vz4 ", "español: á é í ó ú ñ Á É Í Ó Ú Ñ "),  # any Unicode, any layout
    ("wq", "wq"),  # word: true waits for a separator...
    ("wq.", "by the way."),  # ...and keeps it
    ("wqn ", "wqn "),
    ("x;zsig ", "xBest regards,\n "),  # symbol triggers fire anywhere
    ("kq", "only here"),  # only_in matches this test's own python.exe...
    ("kj ", "kj "),  # ...and a snippet limited to another app stays silent
    (HOTKEY_CHORD, "hotkey works"),  # global hotkey, typed after the keys are released
    (
        SELECTION_CASE,
        "HELLO",
    ),  # {selection}: Ctrl+C round-trip, then typed over the selection
]


def wait_foreground(root: tk.Tk, timeout: float = 3.0) -> bool:
    """Wait until the Tk window is the OS foreground window, so keys land in it."""
    hwnd = int(root.wm_frame(), 16)
    # Windows refuses focus changes from background processes unless they just sent input;
    # an F24 tap qualifies without side effects (Alt would open the window menu).
    if user32.GetForegroundWindow() != hwnd:
        press(F24)
        press(F24, up=True)
        user32.SetForegroundWindow(wt.HWND(hwnd))
    deadline = time.time() + timeout
    while time.time() < deadline:
        root.update()
        if user32.GetForegroundWindow() == hwnd:
            time.sleep(0.2)  # let KeySense see the focus change first
            return True
        time.sleep(0.05)
    return False


def click(widget: tk.Widget) -> None:
    """Left-click inside a widget, like a user putting the caret into a field."""
    widget.update()
    user32.SetCursorPos(widget.winfo_rootx() + 20, widget.winfo_rooty() + 10)
    user32.mouse_event(0x0002, 0, 0, 0, 0)  # left down
    user32.mouse_event(0x0004, 0, 0, 0, 0)  # left up
    time.sleep(0.1)


def has_clipboard(root: tk.Tk) -> bool:
    """True when the clipboard holds text Tk can read."""
    try:
        root.clipboard_get()
        return True
    except tk.TclError:
        return False


def chord(vks: list[int]) -> None:
    """Press keys in order, then release them in reverse, like a human shortcut."""
    for vk in vks:
        press(vk)
    time.sleep(0.05)
    for vk in reversed(vks):
        press(vk, up=True)


def main() -> int:
    """Install the temporary hotkey pack, run every case, and always clean up."""
    E2E_PACK.write_text(E2E_PACK_YAML, encoding="utf-8")
    time.sleep(1)  # let the file watcher register the hotkey
    try:
        return run_cases()
    finally:
        E2E_PACK.unlink(missing_ok=True)


def run_cases() -> int:
    """Run every case in a fresh text box and report mismatches."""
    sys.stdout.reconfigure(encoding="utf-8")
    root = tk.Tk()
    root.title("KeySense E2E")
    box = tk.Text(root, width=80, height=10)
    box.pack()
    failures = []

    root.update()
    for typed, expected in CASES:
        box.delete("1.0", "end")
        root.lift()
        root.attributes("-topmost", True)
        root.focus_force()
        box.focus_set()
        if not wait_foreground(root):
            failures.append((typed, "<test window focused>", "<focus elsewhere>"))
            continue
        click(
            box
        )  # clearing the box from code is invisible to KeySense; a user would click
        if typed == HOTKEY_CHORD:
            chord([CTRL, ALT, SHIFT, F9])
        elif typed == SELECTION_CASE:
            type_keys("hello")
            chord([SHIFT, HOME])
            clip_before = root.clipboard_get() if has_clipboard(root) else None
            chord([CTRL, ALT, SHIFT, F10])
        else:
            type_keys(typed)
        deadline = time.time() + 1.5
        while time.time() < deadline:
            root.update()
            time.sleep(0.05)
        got = box.get("1.0", "end-1c")
        if (
            typed == SELECTION_CASE
            and has_clipboard(root)
            and root.clipboard_get() != clip_before
        ):
            failures.append((typed, "clipboard restored", "clipboard changed"))
        want = typed if expected is None else expected
        status = "ok  " if got == want else "FAIL"
        print(f"{status} {typed!r:12} -> {got!r}")
        if got != want:
            failures.append((typed, want, got))

    root.destroy()
    for typed, want, got in failures:
        print(f"\n{typed!r}\n  want {want!r}\n  got  {got!r}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
