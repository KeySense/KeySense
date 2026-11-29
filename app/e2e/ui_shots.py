"""Headless UI walkthrough: screenshots every page and drawer without touching the desktop.

Runs the real Svelte UI from the Vite dev server in headless Chrome, with Tauri's IPC
(``window.__TAURI_INTERNALS__``) replaced by fixture data, so it never steals focus
or types into other windows. It checks layout and interactions, not the Rust side.

Run (with ``pnpm dev`` or ``pnpm tauri dev`` serving http://localhost:1420):
``uv run --no-project --with playwright python app/e2e/ui_shots.py OUT_DIR``
"""

import json
import sys
from pathlib import Path

from playwright.sync_api import Browser, Page, sync_playwright

STATE = {
    "packs": [
        {
            "file": "examples.yml",
            "name": "Examples",
            "description": "Starter snippets showing every feature.",
            "enabled": True,
            "snippets": [
                {"trigger": "gg", "replace": "good game"},
                {"trigger": "btw", "replace": "by the way", "word": True},
                {
                    "trigger": ";sig",
                    "replace": "Best regards,\n{cursor}",
                    "only_in": ["OUTLOOK.EXE"],
                },
                {"trigger": ";now", "replace": "{date:%d/%m/%Y} {time}"},
            ],
            "hotkeys": [
                {"keys": "ctrl+alt+e", "replace": "liam@example.com"},
                {
                    "keys": "ctrl+alt+g",
                    "open": "https://www.google.com/search?q={selection:url}",
                },
                {
                    "keys": "ctrl+alt+j",
                    "run": "python scripts/pretty_json.py",
                    "only_in": ["Code.exe"],
                },
            ],
            "pendingCommands": [],
        },
        {
            "file": "gaming.yml",
            "name": "Gaming",
            "description": "Quick chat for games.",
            "enabled": False,
            "snippets": [
                {"trigger": "glhf", "replace": "good luck, have fun", "word": True}
            ],
            "hotkeys": [
                {"keys": "ctrl+alt+x", "run": "powershell -File scripts\\cleanup.ps1"}
            ],
            "pendingCommands": ["powershell -File scripts\\cleanup.ps1"],
        },
    ],
    "settings": {"exclude": ["valorant.exe"], "pause_hotkey": "ctrl+alt+p"},
    "errors": [],
    "paused": False,
    "autostart": True,
    "configDir": "C:\\Users\\you\\AppData\\Roaming\\com.keysense.app",
}

TEMPLATES = [
    {
        "id": "gaming",
        "name": "Gaming",
        "description": "Quick chat for games.",
        "snippets": 6,
    },
    {
        "id": "email-pt-br",
        "name": "E-mail (Português)",
        "description": "Saudações e fechamentos.",
        "snippets": 6,
    },
    {
        "id": "email-es",
        "name": "E-mail (Español)",
        "description": "Saludos y despedidas.",
        "snippets": 6,
    },
]

# Minimal stand-in for the Tauri v2 IPC bridge used by @tauri-apps/api.
MOCK = """
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
  transformCallback: (cb) => { const id = Math.random(); window["_" + id] = cb; return id; },
  invoke: async (cmd, args) => {
    const fixtures = { get_state: STATE, templates: TEMPLATES, running_apps: ["Code.exe", "chrome.exe", "Discord.exe"] };
    if (cmd in fixtures) return structuredClone(fixtures[cmd]);
    if (cmd === "preview") return { text: args.template.replace("{cursor}", ""), cursorBack: args.template.includes("{cursor}") ? 0 : null };
    if (cmd === "plugin:window|is_maximized") return false;
    if (cmd === "plugin:app|version") return "2.0.0";
    if (cmd === "check_update") return { version: "2.1.0" };
    return null;
  },
};
""".replace("STATE", json.dumps(STATE)).replace("TEMPLATES", json.dumps(TEMPLATES))


def shot(page: Page, out: Path, name: str) -> None:
    """Save a screenshot after animations settle."""
    page.wait_for_timeout(400)
    page.screenshot(path=out / f"{name}.png")


def main(root: Path) -> None:
    """Run the walkthrough once per color scheme (the app follows the system by default)."""
    errors: list[str] = []
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="chrome")
        for scheme in ("dark", "light"):
            walk(browser, root / scheme, scheme, errors)
        browser.close()

    if errors:
        sys.exit("page errors:\n" + "\n".join(errors))
    print(f"ok, screenshots in {root}")


def walk(browser: Browser, out: Path, scheme: str, errors: list[str]) -> None:
    """Visit every page, open each editor, and screenshot along the way."""
    out.mkdir(parents=True, exist_ok=True)
    page = browser.new_page(
        viewport={"width": 1100, "height": 720}, color_scheme=scheme
    )
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(MOCK)

    page.goto("http://localhost:1420/")
    page.get_by_text("good game").wait_for()
    shot(page, out, "1-snippets")
    page.get_by_text("Best regards").click()
    shot(page, out, "2-snippet-editor")
    page.get_by_text("OUTLOOK.EXE").last.scroll_into_view_if_needed()
    shot(page, out, "2b-snippet-only-in")
    page.keyboard.press("Escape")
    page.get_by_role("button", name="New snippet").click()
    page.get_by_placeholder(";sig").fill("gg")
    shot(page, out, "3-snippet-duplicate")
    page.keyboard.press("Escape")

    page.get_by_role("link", name="Hotkeys").click()
    page.get_by_text("liam@example.com").wait_for()
    shot(page, out, "4-hotkeys")
    page.get_by_text("liam@example.com").click()
    page.get_by_role("button", name="Ctrl Alt E", exact=True).click()
    page.keyboard.press("Control+Shift+KeyK")
    shot(page, out, "5-hotkey-recorded")
    page.keyboard.press("Escape")
    page.get_by_text("google.com/search").click()
    shot(page, out, "5b-hotkey-open")
    page.get_by_role("button", name="Run command").click()
    page.get_by_role("checkbox").check()
    shot(page, out, "5c-hotkey-run")
    page.keyboard.press("Escape")

    page.get_by_role("link", name="Packs").click()
    page.get_by_text("Templates").wait_for()
    shot(page, out, "6-packs")

    page.get_by_role("link", name="Settings").click()
    page.get_by_text("Running now").wait_for()
    shot(page, out, "7-settings")
    page.close()


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "ui-shots"))
