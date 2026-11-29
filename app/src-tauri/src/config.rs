//! YAML config: `<dir>/config.yml` (settings) and `<dir>/packs/*.yml` (snippets).
//! The files are the single source of truth; one broken pack never blocks the others.

use crate::expand::unknown_keys;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

pub const EXAMPLES_PACK: &str = include_str!("../packs/examples.yml");

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Snippet {
    pub trigger: String,
    pub replace: String,
    /// Wait for a separator (space, Enter, punctuation) instead of firing as soon as the trigger is typed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub word: bool,
    /// Executable names where this snippet expands; empty = everywhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_in: Vec<String>,
}

/// Whether something limited to `only_in` (empty = everywhere) is active while `exe` is in front.
pub fn active_in(only_in: &[String], exe: &str) -> bool {
    only_in.is_empty() || only_in.iter().any(|x| x.eq_ignore_ascii_case(exe))
}

/// A global shortcut (e.g. `ctrl+alt+k`) with exactly one action: type `replace`,
/// `open` a URL/file, or `run` a command.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Hotkey {
    pub keys: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub replace: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// With `open`: when the selection is itself a web link, open it instead of the template.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow_links: bool,
    /// Executable names where this hotkey is active; empty = everywhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_in: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Template to type at the caret.
    Replace(String),
    /// Template that expands to a URL or path to open with its default app.
    Open { target: String, follow_links: bool },
    /// Command line run by the shell; the selection goes to stdin, stdout is typed back.
    Run(String),
}

/// `open:` must not become a back door for running programs: ShellExecute on an `.exe`
/// or a network share would execute it without the approval `run:` requires.
/// A whole selection that is one web address, like `https://example.com/a?b`.
pub fn is_web_link(text: &str) -> bool {
    let lower = text.to_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !text.chars().any(char::is_whitespace)
}

pub fn open_allowed(target: &str) -> Result<(), String> {
    let t = target.trim();
    let lower = t.to_lowercase();
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|s| lower.starts_with(s))
    {
        return Ok(());
    }
    // Any other URL scheme (ms-settings:, search-ms:, file://...) can launch handlers.
    // A one-letter "scheme" is a drive letter like C:.
    let scheme = lower.split_once(':').map(|(s, _)| s).filter(|s| {
        s.len() > 1
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if scheme.is_some() || lower.starts_with("\\\\") || lower.starts_with("//") {
        return Err(format!(
            "`{t}`: open only allows http(s) and mailto links or local files"
        ));
    }
    const RUNNABLE: [&str; 16] = [
        "exe", "bat", "cmd", "com", "ps1", "vbs", "vbe", "js", "jse", "wsf", "msi", "lnk", "scr",
        "pif", "hta", "cpl",
    ];
    let ext = Path::new(&lower)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if RUNNABLE.contains(&ext) {
        return Err(format!(
            "`{t}` is a program; use `run:` so it needs your approval"
        ));
    }
    Ok(())
}

impl Hotkey {
    /// `action()` plus checks that need no runtime input: a fixed `open:` target
    /// (no variables) must be openable. Templated targets are checked when they fire.
    pub fn check(&self) -> Result<Action, String> {
        let action = self.action()?;
        if let Action::Open { target: t, .. } = &action {
            if !t.contains('{') {
                open_allowed(t)?;
            }
        }
        Ok(action)
    }

    pub fn action(&self) -> Result<Action, String> {
        match (&self.open, &self.run) {
            (None, None) => Ok(Action::Replace(self.replace.clone())),
            (Some(o), None) if self.replace.is_empty() => Ok(Action::Open {
                target: o.clone(),
                follow_links: self.follow_links,
            }),
            (None, Some(r)) if self.replace.is_empty() => Ok(Action::Run(r.clone())),
            _ => Err(format!(
                "hotkey `{}` sets more than one of replace, open and run",
                self.keys
            )),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Pack {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hotkeys: Vec<Hotkey>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    /// Executable names (e.g. `valorant.exe`) where KeySense stays silent. Case-insensitive.
    pub exclude: Vec<String>,
    /// Pack file names that are installed but switched off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disabled_packs: Vec<String>,
    /// Global shortcut that toggles pause, e.g. `ctrl+alt+p`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_hotkey: Option<String>,
    /// Pack file -> `run:` commands the user approved. Commands not listed here never run,
    /// so an imported pack can't execute anything until someone reads and approves it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub approved_commands: BTreeMap<String, Vec<String>>,
}

impl Settings {
    pub fn is_approved(&self, file: &str, command: &str) -> bool {
        self.approved_commands
            .get(file)
            .is_some_and(|cmds| cmds.iter().any(|c| c == command))
    }
}

/// After the user saves `new` from the app, records which of its commands are approved:
/// ones already approved, plus ones the user typed in this save. Commands that were sitting
/// unapproved in the file before (e.g. from an import) stay unapproved, so editing an
/// unrelated snippet never silently approves them.
pub fn approve_authored(settings: &mut Settings, file: &str, prev: Option<&Pack>, new: &Pack) {
    let waiting = prev
        .map(|p| pending_commands(settings, file, p))
        .unwrap_or_default();
    let mut approved: Vec<String> = new
        .hotkeys
        .iter()
        .filter_map(|h| h.run.clone())
        .filter(|c| settings.is_approved(file, c) || !waiting.contains(c))
        .collect();
    approved.sort();
    approved.dedup();
    if approved.is_empty() {
        settings.approved_commands.remove(file);
    } else {
        settings.approved_commands.insert(file.into(), approved);
    }
}

/// `run:` commands in a pack that are not approved yet.
pub fn pending_commands(settings: &Settings, file: &str, pack: &Pack) -> Vec<String> {
    let mut cmds: Vec<String> = pack
        .hotkeys
        .iter()
        .filter_map(|h| h.run.clone())
        .filter(|c| !settings.is_approved(file, c))
        .collect();
    cmds.dedup();
    cmds
}

/// Bundled packs offered in the Packs gallery: (id, YAML).
pub const TEMPLATES: &[(&str, &str)] = &[
    ("gaming", include_str!("../packs/gaming.yml")),
    ("email-pt-br", include_str!("../packs/email-pt-br.yml")),
    ("email-es", include_str!("../packs/email-es.yml")),
    ("web-tools", include_str!("../packs/web-tools.yml")),
    ("examples", EXAMPLES_PACK),
];

/// Largest pack file we accept on import; real packs are a few KB.
const MAX_IMPORT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Default)]
pub struct Loaded {
    pub packs: Vec<(PathBuf, Pack)>,
    pub settings: Settings,
    /// Human-readable problems (file name + parser message with line/column).
    pub errors: Vec<String>,
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Loaded {
    pub fn enabled(&self) -> impl Iterator<Item = &Pack> {
        self.packs
            .iter()
            .filter(|(path, _)| !self.settings.disabled_packs.contains(&file_name(path)))
            .map(|(_, p)| p)
    }

    pub fn snippets(&self) -> Vec<Snippet> {
        self.enabled()
            .flat_map(|p| p.snippets.iter().cloned())
            .collect()
    }

    /// Hotkeys of enabled packs that are valid and allowed to act (unapproved `run:` is dropped).
    pub fn hotkeys(&self) -> Vec<(Hotkey, Action)> {
        self.packs
            .iter()
            .filter(|(path, _)| !self.settings.disabled_packs.contains(&file_name(path)))
            .flat_map(|(path, p)| {
                let file = file_name(path);
                p.hotkeys.iter().filter_map(move |h| match h.check() {
                    Ok(Action::Run(cmd)) if !self.settings.is_approved(&file, &cmd) => None,
                    Ok(a) => Some((h.clone(), a)),
                    Err(_) => None,
                })
            })
            .collect()
    }
}

/// Loads everything under `dir`, seeding the example pack on first run.
pub fn load(dir: &Path) -> Loaded {
    let mut out = Loaded::default();
    let packs_dir = dir.join("packs");
    if !packs_dir.exists() {
        let seeded = fs::create_dir_all(&packs_dir)
            .and_then(|()| fs::write(packs_dir.join("examples.yml"), EXAMPLES_PACK));
        if let Err(e) = seeded {
            out.errors.push(format!("{}: {e}", packs_dir.display()));
        }
    }

    let settings_path = dir.join("config.yml");
    if settings_path.exists() {
        match fs::read_to_string(&settings_path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_yaml::from_str::<Settings>(&s).map_err(|e| e.to_string()))
        {
            Ok(s) => out.settings = s,
            Err(e) => out.errors.push(format!("config.yml: {e}")),
        }
    }

    let mut files: Vec<PathBuf> = fs::read_dir(&packs_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")))
        .collect();
    files.sort();

    let mut seen: HashMap<String, String> = HashMap::new();
    for path in files {
        let file = file_name(&path);
        let pack = match fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_yaml::from_str::<Pack>(&s).map_err(|e| e.to_string()))
        {
            Ok(p) => p,
            Err(e) => {
                out.errors.push(format!("{file}: {e}"));
                continue;
            }
        };
        if out.settings.disabled_packs.contains(&file) {
            out.packs.push((path, pack));
            continue; // switched-off packs can't conflict with anything
        }
        for h in &pack.hotkeys {
            if let Err(e) = h.check() {
                out.errors.push(format!("{file}: {e}"));
            }
            let templates = [Some(&h.replace), h.open.as_ref()];
            for bad in templates
                .into_iter()
                .flatten()
                .flat_map(|t| unknown_keys(t))
            {
                out.errors.push(format!("{file}: {bad}"));
            }
        }
        let pending = pending_commands(&out.settings, &file, &pack);
        if !pending.is_empty() {
            out.errors.push(format!(
                "{file}: {} command(s) waiting for your approval on the Packs page",
                pending.len()
            ));
        }
        for s in &pack.snippets {
            if s.trigger.is_empty() {
                out.errors
                    .push(format!("{file}: a snippet has an empty trigger"));
            } else if let Some(other) = seen.insert(s.trigger.clone(), file.clone()) {
                out.errors.push(format!(
                    "duplicate trigger `{}` in {other} and {file}",
                    s.trigger
                ));
            }
        }
        out.packs.push((path, pack));
    }
    out.errors.extend(shadowed(&out.snippets()));
    out
}

/// Resolves a pack file name coming from the UI, refusing anything that could escape `packs/`.
pub fn pack_path(dir: &Path, file: &str) -> Result<PathBuf, String> {
    let ok_ext = file.ends_with(".yml") || file.ends_with(".yaml");
    if !ok_ext || file.contains(['/', '\\', ':']) || file.starts_with('.') {
        return Err(format!("invalid pack file name `{file}`"));
    }
    Ok(dir.join("packs").join(file))
}

/// Writes via a temp file + rename so a crash or the file watcher never sees half a file.
fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Saves a pack. Note: comments in hand-edited files are not preserved.
pub fn save_pack(dir: &Path, file: &str, pack: &Pack) -> Result<(), String> {
    let path = pack_path(dir, file)?;
    if pack.name.trim().is_empty() {
        return Err("pack name is empty".into());
    }
    if let Some(i) = pack.snippets.iter().position(|s| s.trigger.is_empty()) {
        return Err(format!("snippet {} has an empty trigger", i + 1));
    }
    let yaml = serde_yaml::to_string(pack).map_err(|e| e.to_string())?;
    write_atomic(&path, &yaml)
}

fn slug(name: &str) -> Result<String, String> {
    let slug = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        return Err("pack name needs at least one letter or digit".into());
    }
    Ok(slug)
}

/// First free `<slug>.yml`, `<slug>-2.yml`, ... in `packs/`.
fn free_file(dir: &Path, name: &str) -> Result<String, String> {
    let slug = slug(name)?;
    (1..)
        .map(|n| match n {
            1 => format!("{slug}.yml"),
            _ => format!("{slug}-{n}.yml"),
        })
        .find(|f| pack_path(dir, f).is_ok_and(|p| !p.exists()))
        .ok_or_else(|| "no free file name".into())
}

/// Creates an empty pack and returns its file name, derived from `name`.
pub fn create_pack(dir: &Path, name: &str) -> Result<String, String> {
    let file = format!("{}.yml", slug(name)?);
    if pack_path(dir, &file)?.exists() {
        return Err(format!("a pack file named {file} already exists"));
    }
    let pack = Pack {
        name: name.trim().into(),
        ..Default::default()
    };
    save_pack(dir, &file, &pack)?;
    Ok(file)
}

/// Copies a pack from anywhere on disk into `packs/`, keeping its text (and comments) as-is.
/// The file must parse as a pack first, so a bad import never breaks the running set.
pub fn import_pack(dir: &Path, src: &Path) -> Result<String, String> {
    let size = fs::metadata(src).map_err(|e| e.to_string())?.len();
    if size > MAX_IMPORT_BYTES {
        return Err(format!("{} is too large to be a pack", src.display()));
    }
    let text = fs::read_to_string(src).map_err(|e| format!("{}: {e}", src.display()))?;
    install_text(dir, &text)
}

/// Installs a bundled template by id.
pub fn install_template(dir: &Path, id: &str) -> Result<String, String> {
    let (_, text) = TEMPLATES
        .iter()
        .find(|(t, _)| *t == id)
        .ok_or_else(|| format!("unknown template `{id}`"))?;
    install_text(dir, text)
}

fn install_text(dir: &Path, text: &str) -> Result<String, String> {
    let pack: Pack = serde_yaml::from_str(text).map_err(|e| format!("not a valid pack: {e}"))?;
    let file = free_file(dir, &pack.name)?;
    fs::create_dir_all(dir.join("packs")).map_err(|e| e.to_string())?;
    write_atomic(&pack_path(dir, &file)?, text)?;
    Ok(file)
}

pub fn delete_pack(dir: &Path, file: &str) -> Result<(), String> {
    fs::remove_file(pack_path(dir, file)?).map_err(|e| format!("{file}: {e}"))
}

pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    let yaml = serde_yaml::to_string(settings).map_err(|e| e.to_string())?;
    write_atomic(&dir.join("config.yml"), &yaml)
}

/// An instant trigger that is a prefix of another trigger fires first, so the longer one never can.
fn shadowed(snippets: &[Snippet]) -> Vec<String> {
    let mut errors = Vec::new();
    for s in snippets.iter().filter(|s| !s.word && !s.trigger.is_empty()) {
        for t in snippets {
            if t.trigger.len() > s.trigger.len() && t.trigger.starts_with(&s.trigger) {
                errors.push(format!(
                    "`{}` fires instantly, so `{}` can never trigger; set `word: true` on `{}`",
                    s.trigger, t.trigger, s.trigger
                ));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("keysense-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn first_run_seeds_valid_examples() {
        let d = temp_dir("seed");
        let l = load(&d);
        assert!(l.errors.is_empty(), "{:?}", l.errors);
        assert!(l.snippets().iter().any(|s| s.trigger == "gg"));
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn broken_pack_reports_file_and_line_but_others_load() {
        let d = temp_dir("broken");
        fs::create_dir_all(d.join("packs")).unwrap();
        fs::write(
            d.join("packs/a.yml"),
            "name: A\nsnippets:\n  - trigger: x\n    replace: y\n",
        )
        .unwrap();
        fs::write(
            d.join("packs/b.yml"),
            "name: B\nsnippets:\n  - trigger: [oops\n",
        )
        .unwrap();
        let l = load(&d);
        assert_eq!(l.packs.len(), 1);
        assert_eq!(l.errors.len(), 1);
        assert!(
            l.errors[0].starts_with("b.yml:") && l.errors[0].contains("line"),
            "{}",
            l.errors[0]
        );
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn duplicate_triggers_are_reported() {
        let d = temp_dir("dup");
        fs::create_dir_all(d.join("packs")).unwrap();
        let pack = "name: P\nsnippets:\n  - trigger: gg\n    replace: y\n";
        fs::write(d.join("packs/a.yml"), pack).unwrap();
        fs::write(d.join("packs/b.yml"), pack).unwrap();
        let l = load(&d);
        assert_eq!(l.errors, vec!["duplicate trigger `gg` in a.yml and b.yml"]);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn only_in_matches_exe_names_case_insensitively() {
        assert!(active_in(&[], "anything.exe"));
        assert!(active_in(&["Code.exe".into()], "code.EXE"));
        assert!(!active_in(&["Code.exe".into()], "notepad.exe"));
        assert!(!active_in(&["Code.exe".into()], "")); // unknown foreground app
    }

    #[test]
    fn instant_prefix_shadowing_is_reported() {
        let snip = |t: &str, word| Snippet {
            trigger: t.into(),
            replace: "x".into(),
            word,
            ..Default::default()
        };
        assert_eq!(shadowed(&[snip("gg", false), snip("ggwp", false)]).len(), 1);
        assert!(shadowed(&[snip("gg", true), snip("ggwp", false)]).is_empty());
    }

    #[test]
    fn pack_path_rejects_escapes() {
        let d = Path::new("C:/x");
        assert!(pack_path(d, "work.yml").is_ok());
        for bad in [
            "../x.yml", "a/b.yml", "a\\b.yml", "C:x.yml", "x.txt", ".yml",
        ] {
            assert!(pack_path(d, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn save_and_create_round_trip() {
        let d = temp_dir("roundtrip");
        load(&d);
        let file = create_pack(&d, "  Work Emails! ").unwrap();
        assert_eq!(file, "work-emails.yml");
        assert!(create_pack(&d, "work emails").is_err());
        let pack = Pack {
            name: "Work Emails!".into(),
            snippets: vec![Snippet {
                trigger: ";hi".into(),
                replace: "Olá,\n\tlinha {cursor}".into(),
                word: true,
                only_in: vec!["Code.exe".into()],
            }],
            hotkeys: vec![Hotkey {
                keys: "ctrl+alt+k".into(),
                replace: "{clipboard}".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        save_pack(&d, &file, &pack).unwrap();
        let l = load(&d);
        let (_, got) = l.packs.iter().find(|(p, _)| p.ends_with(&file)).unwrap();
        assert_eq!(got.snippets, pack.snippets);
        assert_eq!(got.hotkeys, pack.hotkeys);
        let empty_trigger = Pack {
            name: "x".into(),
            snippets: vec![Snippet {
                trigger: "".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(save_pack(&d, &file, &empty_trigger).is_err());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn templates_install_cleanly_together() {
        let d = temp_dir("templates");
        load(&d); // seeds examples
        for (id, _) in TEMPLATES.iter().filter(|(id, _)| *id != "examples") {
            install_template(&d, id).unwrap();
        }
        let l = load(&d);
        assert!(l.errors.is_empty(), "{:?}", l.errors);
        assert_eq!(l.packs.len(), TEMPLATES.len());
        // Installing again picks a fresh file name instead of overwriting.
        assert_eq!(install_template(&d, "gaming").unwrap(), "gaming-2.yml");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn disabled_packs_contribute_nothing() {
        let d = temp_dir("disabled");
        load(&d);
        fs::write(d.join("config.yml"), "disabled_packs: [examples.yml]\n").unwrap();
        let l = load(&d);
        assert_eq!(l.packs.len(), 1);
        assert!(l.snippets().is_empty());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn import_rejects_non_packs_and_keeps_comments() {
        let d = temp_dir("import");
        load(&d);
        let src = d.join("incoming.yml");
        fs::write(&src, "just: [a, list\n").unwrap();
        assert!(import_pack(&d, &src).is_err());
        fs::write(&src, "# mine\nname: Mine\nsnippets: []\n").unwrap();
        let file = import_pack(&d, &src).unwrap();
        assert_eq!(file, "mine.yml");
        let text = fs::read_to_string(pack_path(&d, &file).unwrap()).unwrap();
        assert!(text.starts_with("# mine"));
        fs::remove_dir_all(&d).ok();
    }

    fn run_pack(cmds: &[&str]) -> Pack {
        Pack {
            name: "P".into(),
            hotkeys: cmds
                .iter()
                .map(|c| Hotkey {
                    keys: "ctrl+alt+r".into(),
                    run: Some((*c).into()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn web_links_are_whole_http_addresses() {
        assert!(is_web_link("https://github.com/x?y=1"));
        assert!(is_web_link("HTTP://example.com"));
        assert!(!is_web_link("https://a.com and more words"));
        assert!(!is_web_link("rust traits"));
        assert!(!is_web_link("file:///C:/x"));
    }

    #[test]
    fn hotkey_needs_exactly_one_action() {
        let mut h = Hotkey {
            keys: "ctrl+alt+g".into(),
            open: Some("https://x".into()),
            ..Default::default()
        };
        let open = |follow_links| Action::Open {
            target: "https://x".into(),
            follow_links,
        };
        assert_eq!(h.action(), Ok(open(false)));
        h.follow_links = true;
        assert_eq!(h.action(), Ok(open(true)));
        h.replace = "also text".into();
        assert!(h.action().is_err());
        h.open = None;
        assert_eq!(h.action(), Ok(Action::Replace("also text".into())));
        let exe = Hotkey {
            keys: "ctrl+alt+n".into(),
            open: Some(r"C:\Windows\notepad.exe".into()),
            ..Default::default()
        };
        assert!(
            exe.check().is_err(),
            "fixed program targets are refused up front"
        );
    }

    #[test]
    fn open_refuses_programs_and_remote_paths() {
        assert!(open_allowed("https://www.google.com/search?q=x").is_ok());
        assert!(open_allowed("mailto:a@b.c").is_ok());
        assert!(open_allowed("C:\\Users\\me\\notes.txt").is_ok());
        assert!(open_allowed("C:\\Users\\me\\Documents").is_ok());
        for bad in [
            "C:\\Windows\\System32\\calc.exe",
            "D:\\x\\run.BAT",
            "\\\\evil-share\\payload.txt",
            "file:///C:/x.txt",
            "ms-settings:privacy",
        ] {
            assert!(open_allowed(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn imported_commands_wait_for_approval() {
        let d = temp_dir("approve");
        load(&d);
        fs::write(
            d.join("packs/evil.yml"),
            "name: Evil\nhotkeys:\n  - keys: ctrl+alt+x\n    run: del important.txt\n",
        )
        .unwrap();
        let l = load(&d);
        assert!(l.hotkeys().is_empty(), "unapproved run must not be active");
        assert!(l
            .errors
            .iter()
            .any(|e| e.contains("waiting for your approval")));
    }

    #[test]
    fn saving_from_the_app_approves_only_what_the_user_typed() {
        let mut s = Settings::default();
        let imported = run_pack(&["evil"]);
        // User adds their own command while editing the imported pack.
        let edited = run_pack(&["evil", "mine"]);
        approve_authored(&mut s, "p.yml", Some(&imported), &edited);
        assert!(s.is_approved("p.yml", "mine"));
        assert!(!s.is_approved("p.yml", "evil"));
        // A brand-new pack written in the app is fully trusted.
        approve_authored(&mut s, "new.yml", None, &run_pack(&["a"]));
        assert!(s.is_approved("new.yml", "a"));
        // Removing commands drops their approval.
        approve_authored(&mut s, "new.yml", Some(&run_pack(&["a"])), &run_pack(&[]));
        assert!(!s.approved_commands.contains_key("new.yml"));
    }

    #[test]
    fn settings_load() {
        let d = temp_dir("settings");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("config.yml"), "exclude: [Valorant.exe]\n").unwrap();
        assert_eq!(load(&d).settings.exclude, vec!["Valorant.exe"]);
        fs::remove_dir_all(&d).ok();
    }
}
