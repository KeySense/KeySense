# Pack format

A pack is one YAML file in the `packs` folder of the KeySense config directory:

```
%APPDATA%\com.keysense.app\
  config.yml        settings
  packs\
    examples.yml    one pack per file
    work.yml
```

Open the folder from the tray menu ("Open config folder") or from Settings.
KeySense watches it, so changes apply as soon as you save.
Saving a pack from inside KeySense rewrites the file, which drops any comments in it.

## Example

```yaml
name: Work
description: Things I type every day.   # optional, shown on the Packs page
snippets:
  - trigger: ;sig
    replace: |-
      Best regards,
      Liam
  - trigger: btw
    replace: by the way
    word: true
  - trigger: ;today
    replace: "{date:%d/%m/%Y}"
hotkeys:
  - keys: ctrl+alt+e
    replace: liam@example.com
```

## Snippets

| Field | Required | Meaning |
|---|---|---|
| `trigger` | yes | What you type. |
| `replace` | yes | What it becomes. Multiline text is fine; use YAML's `\|-` block for it. |
| `word` | no | `true` waits for a space, Enter, Tab or punctuation before expanding. Default `false`. |
| `only_in` | no | Executable names where the snippet expands, e.g. `[OUTLOOK.EXE, Discord.exe]`. Everywhere else the trigger is just typed. |

### When a snippet fires

By default a snippet fires the moment the last character of the trigger is typed.

A trigger that starts with a letter or digit only fires at the start of a word, so `gg` never fires inside `eggs`.
It still fires at the start of longer words: an instant `gg` turns `ggwp` into `good gamewp`.

A trigger that starts with a symbol, like `;sig`, fires anywhere, even right after other text.
A symbol prefix is the usual way to avoid accidental expansions.

With `word: true` the snippet waits for a separator (space, Enter, Tab or punctuation), and that separator is kept after the replacement.
Use it when the trigger is also the start of real words.

If an instant trigger is the beginning of another trigger (`gg` and `ggwp`), the longer one could never be typed.
KeySense reports this as a problem; set `word: true` on the shorter one.

Duplicate triggers across enabled packs are also reported.

## Variables

Variables work in snippets and hotkeys.

| Variable | Becomes |
|---|---|
| `{date}` | Today, as `2026-11-28`. |
| `{date:FORMAT}` | Today in a custom format, e.g. `{date:%d/%m/%Y}`. |
| `{time}` | Now, as `14:05`. |
| `{time:FORMAT}` | Now in a custom format, e.g. `{time:%H:%M:%S}`. |
| `{clipboard}` | The text on the clipboard. |
| `{selection}` | The text highlighted when a hotkey was pressed. Hotkeys only. |
| `{cursor}` | Where the caret ends up after expanding. Put it after any `{key:...}`. |
| `{key:COMBO}` | Presses a key instead of typing text, e.g. `{key:enter}`, `{key:tab}`, `{key:ctrl+s}`. |

Formats use [strftime syntax](https://docs.rs/chrono/latest/chrono/format/strftime/index.html).
Write `{{` and `}}` for literal braces.
Unknown variables and invalid formats are typed as written, so mistakes stay visible.

### Filters

`{clipboard}` and `{selection}` accept filters after a colon, applied left to right with `|`:

| Filter | Does |
|---|---|
| `upper` | UPPERCASE |
| `lower` | lowercase |
| `trim` | Removes spaces and line breaks at both ends. |
| `url` | Encodes the text for use inside a link, e.g. a search query. |

Example: `{selection:trim|url}`.

### How `{selection}` works

Windows has no direct way to read another app's selection.
When a hotkey uses `{selection}`, KeySense presses Ctrl+C for you, reads the text, and puts your clipboard back exactly as it was (text, images and copied files included).
If nothing is selected, `{selection}` is empty.
Snippets never read the selection: you just typed the trigger, so nothing is highlighted, and Ctrl+C in a terminal would stop the running program.

## Hotkeys

Each hotkey does exactly one thing: `replace`, `open` or `run`.

```yaml
hotkeys:
  - keys: ctrl+alt+g                      # search the highlighted text
    open: "https://www.google.com/search?q={selection:trim|url}"
  - keys: ctrl+alt+k                      # UPPERCASE the highlighted text
    replace: "{selection:upper}"
  - keys: ctrl+alt+j                      # your own script, only in VS Code
    run: python scripts/pretty_json.py
    only_in: [Code.exe]
```

| Field | Required | Meaning |
|---|---|---|
| `keys` | yes | Modifiers and a key joined by `+`: `ctrl`, `alt`, `shift`, `super` (the Windows key), then a letter, digit, `F1`-`F24`, `space`, `numpad1` and so on. |
| `replace` | one of these | Text to type at the caret. Typing over a selection replaces it. |
| `open` | one of these | A web or `mailto:` link, or a document on your PC, opened with its default app. Variables work, so `{selection:url}` builds a search link. |
| `run` | one of these | A command line, run by `cmd` in the KeySense config folder. |
| `follow_links` | no | With `open`: if the highlighted text is itself a web link, open that link instead. Turns a search hotkey into "search it, or go there if it's already a URL". |
| `only_in` | no | Executable names where the hotkey is active, e.g. `[Code.exe]`. Everywhere else the keys behave normally. |

Hotkeys work in any app.
KeySense waits until you release the modifier keys before typing.
A shortcut that Windows or another app already owns is reported as a problem.

### Choosing keys

On many keyboard layouts Ctrl+Alt is the same as AltGr.
On a Brazilian ABNT2 keyboard, Ctrl+Alt+Q types `/` and Ctrl+Alt+E types `°`, so a hotkey on those keys would stop you typing them.
The shortcut recorder warns when that happens.
`G`, `H`, `J`, `K`, `F`, `B`, `V` and `X` are free on US, US-International and ABNT2 layouts.

### `run`: scripts

`run` is the way to program anything KeySense doesn't do itself.

- The highlighted text is sent to the command's standard input and in the `KEYSENSE_SELECTION` environment variable.
- Whatever the command prints is typed at the caret, so a script can rewrite the selection.
  Print nothing to just do something in the background.
- A command that fails shows its error message in KeySense.
  One that runs longer than 30 seconds is stopped.
- Put your scripts in a `scripts` folder next to `packs` and refer to them as `scripts\name.py`.

Example `scripts\pretty_json.py`:

```python
import json, sys
print(json.dumps(json.load(sys.stdin), indent=2))
```

### Safety

A `run` command can do anything your user account can.
Commands in packs you import or install from a template stay switched off until you read them on the Packs page and click "I trust these, allow them".
Commands you write in KeySense itself are allowed right away.
Approvals are stored per pack in `config.yml` under `approved_commands`; if someone changes a command, it needs approval again.

`open` refuses programs (`.exe`, `.bat`, `.ps1` and so on), network shares and URL schemes other than `http`, `https` and `mailto`, so it can't be used to run anything without that approval.

## Settings (`config.yml`)

```yaml
exclude: [valorant.exe, WindowsTerminal.exe]   # stay silent in these apps
disabled_packs: [gaming.yml]                    # installed but switched off
pause_hotkey: ctrl+alt+p                        # toggle expansion
approved_commands:                              # run commands you allowed, per pack
  work.yml: [python scripts\pretty_json.py]
```

All fields are optional and are easier to change from the Settings and Packs pages.
