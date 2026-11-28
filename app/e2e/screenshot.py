"""Capture the KeySense window to a PNG without focusing it (PrintWindow, full-content mode).

Run: ``uv run --no-project --with pillow python app/e2e/screenshot.py out.png``
"""

import ctypes
import ctypes.wintypes as wt
import sys

from PIL import Image

user32 = ctypes.WinDLL("user32")
gdi32 = ctypes.WinDLL("gdi32")
user32.FindWindowW.restype = wt.HWND
PW_RENDERFULLCONTENT = 2


def capture(title: str, out: str) -> None:
    """Render the top-level window titled ``title`` into ``out``.

    Raises
    ------
    SystemExit
        If no window with that title exists.
    """
    user32.SetProcessDPIAware()
    hwnd = user32.FindWindowW(None, title)
    if not hwnd:
        sys.exit(f"no window titled {title!r}")
    r = wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    w, h = r.right - r.left, r.bottom - r.top
    hdc = user32.GetWindowDC(hwnd)
    mem = gdi32.CreateCompatibleDC(hdc)
    bmp = gdi32.CreateCompatibleBitmap(hdc, w, h)
    gdi32.SelectObject(mem, bmp)
    user32.PrintWindow(hwnd, mem, PW_RENDERFULLCONTENT)
    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetBitmapBits(bmp, len(buf), buf)
    Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB").save(out)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem)
    user32.ReleaseDC(hwnd, hdc)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "keysense.png"
    capture(sys.argv[2] if len(sys.argv) > 2 else "KeySense", out)
