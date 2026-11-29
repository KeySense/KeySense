<img src="https://raw.githubusercontent.com/KeySense/KeySense/main/img/KeySense%20README.png" alt="KeySense logo"/>

> Type a short trigger anywhere, get the full text. `gg` becomes `good game`.

![release](https://img.shields.io/github/v/release/KeySense/KeySense)
![platform](https://img.shields.io/badge/platform-Windows%2010%2F11-blue)
![built with](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-orange)
![license](https://img.shields.io/badge/license-GPL--3.0-yellow)

![KeySense snippets page](img/screenshot-snippets.png)

## What it does

KeySense is a text expander that runs in your tray.
It watches what you type in any app and swaps triggers for their replacement.

- **Snippets.** `;sig` becomes your e-mail signature, `btw` becomes `by the way`.
  Multiline text, tabs and accents (á, ç, ñ, ã) work on any keyboard layout.
- **Variables.** `{date}`, `{time}`, `{clipboard}`, `{selection}`, `{cursor}` and `{key:enter}`, with filters like `{selection:upper}`.
- **Hotkeys that do things.** Type text, open a link built from the highlighted text (search it on Google, translate it), or run your own script and type its output.
  Hotkeys and snippets can be limited to specific apps.
- **Programmable with real languages.** A `run` hotkey hands the selection to any command (Python, PowerShell, Node) and types back what it prints.
  Commands from imported packs only run after you approve them.
- **Packs.** Snippets live in plain YAML files you can share, import, export and switch on or off.
  Templates for gaming chat, e-mail in Portuguese and Spanish, and web and text tools are built in.
- **Stays out of the way.** Pause from the tray or a shortcut, exclude apps like games or terminals, start with Windows.
- **Light and dark.** Follows your Windows theme, or pick one in Settings.

![Editing a snippet](img/screenshot-editor.png)

## Install

1. Download `KeySense_x.y.z_x64-setup.exe` from [Releases](https://github.com/KeySense/KeySense/releases).
2. Run it. No admin rights needed; it installs for your user only.
3. KeySense opens with an example pack. Type `gg` in any app to try it.

The installer is not code-signed yet, so Windows SmartScreen may warn you.
Choose "More info" and then "Run anyway".

KeySense checks for new versions when it starts and shows an "Update" button in the title bar.
Updates are verified against the project's signing key before they install.

## Releasing

1. Bump `version` in `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml` and `app/package.json`.
2. Merge to `main`, then tag it: `git tag v2.1.0 && git push origin v2.1.0`.
3. The Release workflow builds and signs the installer and opens a draft release.
   Publish the draft; installed copies pick it up on their next start.

Signing needs the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets.
If the key is lost, existing installs can no longer be updated.

## How triggers fire

A snippet fires as soon as you finish typing its trigger.
Triggers that start with a letter only fire at the start of a word, so `gg` never fires inside `eggs`.
Triggers that start with a symbol, like `;sig`, fire anywhere.
Turn on "After space or punctuation" for a snippet that should wait until the word is finished.

The full file format, variables and hotkey syntax are in [docs/pack-format.md](docs/pack-format.md).

## Build from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22+, [pnpm](https://pnpm.io) and the Visual Studio C++ Build Tools.

```shell
cd app
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build --config src-tauri/tauri.unsigned.conf.json
                    # installer in app/src-tauri/target/release/bundle/nsis/
```

Checks that CI runs on every pull request:

```shell
cd app
pnpm check
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Two end-to-end scripts drive the real UI and keyboard; see the docstrings in `app/e2e/`.
`expand_test.py` types into a real window, so keep your hands off the keyboard while it runs.

## Project layout

```
app/src/                    Svelte UI (Snippets, Hotkeys, Packs, Settings)
app/src-tauri/src/
  matcher.rs                trigger matching, pure and unit-tested
  expand.rs                 variable expansion, pure and unit-tested
  config.rs                 YAML packs and settings
  engine.rs                 ties keyboard events to matching and typing
  platform/windows.rs       keyboard hook and text injection (all Win32 calls)
  commands.rs               everything the UI can ask the backend to do
app/src-tauri/packs/        bundled example pack and templates
```

KeySense only keeps the last few typed characters in memory to match triggers.
It never logs or stores keystrokes.

## Donations

KeySense is free, open-source software built in our spare time.
If it saves you time, consider a small donation.

[Donate with PayPal](https://www.paypal.me/ILIAMFTW)

## Contributors

<a href="https://github.com/keysense/keysense/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=keysense/keysense" />
</a>

## License

KeySense was created by [Liam Arguedas](https://github.com/liamarguedas)
and is licensed under the [GPL-3.0 license](/LICENSE).
