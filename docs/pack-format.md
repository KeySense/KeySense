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
| `{cursor}` | Where the caret ends up after expanding. |

Formats use [strftime syntax](https://docs.rs/chrono/latest/chrono/format/strftime/index.html).
Write `{{` and `}}` for literal braces.
Unknown variables and invalid formats are typed as written, so mistakes stay visible.

## Hotkeys

| Field | Required | Meaning |
|---|---|---|
| `keys` | yes | Modifiers and a key joined by `+`: `ctrl`, `alt`, `shift`, `super` (the Windows key), then a letter, digit, `F1`-`F24`, `space`, `numpad1` and so on. |
| `replace` | yes | Text to type at the caret. |

Hotkeys work in any app.
KeySense waits until you release the modifier keys before typing.
A shortcut that Windows or another app already owns is reported as a problem.

## Settings (`config.yml`)

```yaml
exclude: [valorant.exe, WindowsTerminal.exe]   # stay silent in these apps
disabled_packs: [gaming.yml]                    # installed but switched off
pause_hotkey: ctrl+alt+p                        # toggle expansion
```

All fields are optional and are easier to change from the Settings and Packs pages.
