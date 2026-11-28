//! YAML config: `<dir>/config.yml` (settings) and `<dir>/packs/*.yml` (snippets).
//! The files are the single source of truth; one broken pack never blocks the others.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const EXAMPLES_PACK: &str = include_str!("../packs/examples.yml");

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Snippet {
    pub trigger: String,
    pub replace: String,
    /// Wait for a separator (space, Enter, punctuation) instead of firing as soon as the trigger is typed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub word: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Pack {
    pub name: String,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    /// Executable names (e.g. `valorant.exe`) where KeySense stays silent. Case-insensitive.
    pub exclude: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Loaded {
    pub packs: Vec<(PathBuf, Pack)>,
    pub settings: Settings,
    /// Human-readable problems (file name + parser message with line/column).
    pub errors: Vec<String>,
}

impl Loaded {
    pub fn snippets(&self) -> Vec<Snippet> {
        self.packs
            .iter()
            .flat_map(|(_, p)| p.snippets.iter().cloned())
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
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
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

/// Creates an empty pack and returns its file name, derived from `name`.
pub fn create_pack(dir: &Path, name: &str) -> Result<String, String> {
    let slug: String = name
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
    let file = format!("{slug}.yml");
    if pack_path(dir, &file)?.exists() {
        return Err(format!("a pack file named {file} already exists"));
    }
    let pack = Pack {
        name: name.trim().into(),
        snippets: vec![],
    };
    save_pack(dir, &file, &pack)?;
    Ok(file)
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
    fn instant_prefix_shadowing_is_reported() {
        let snip = |t: &str, word| Snippet {
            trigger: t.into(),
            replace: "x".into(),
            word,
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
            }],
        };
        save_pack(&d, &file, &pack).unwrap();
        let l = load(&d);
        let (_, got) = l.packs.iter().find(|(p, _)| p.ends_with(&file)).unwrap();
        assert_eq!(got.snippets, pack.snippets);
        assert!(save_pack(
            &d,
            &file,
            &Pack {
                name: "x".into(),
                snippets: vec![Snippet {
                    trigger: "".into(),
                    replace: "".into(),
                    word: false
                }]
            }
        )
        .is_err());
        fs::remove_dir_all(&d).ok();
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
