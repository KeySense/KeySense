//! Engine thread: hook events -> matcher -> expand -> inject, plus hotkey actions.

use crate::config::{active_in, is_web_link, open_allowed, Action, Settings, Snippet};
use crate::expand::{expand, Ctx, Out};
use crate::matcher::{KeyEvent, Matcher};
use crate::platform;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub enum Msg {
    Key(KeyEvent),
    /// Foreground window changed.
    Focus,
    Reload(Vec<Snippet>, Settings),
    /// A hotkey fired.
    Hotkey(Action),
    /// A `run:` command finished; type its output.
    Typed(String),
}

/// What the engine needs from the rest of the app.
pub struct Io {
    pub clipboard: Box<dyn Fn() -> Option<String> + Send>,
    /// Reports a failed action to the UI.
    pub on_error: Arc<dyn Fn(String) + Send + Sync>,
    /// Called after the foreground app changes (per-app hotkeys).
    pub on_focus: Box<dyn Fn() + Send>,
    /// Working directory for `run:` commands (the config folder).
    pub dir: PathBuf,
}

/// Scripts that hang must not leave a half-typed result minutes later.
const RUN_TIMEOUT: Duration = Duration::from_secs(30);

pub fn spawn(paused: Arc<AtomicBool>, io: Io) -> Sender<Msg> {
    let (tx, rx) = mpsc::channel();
    let me = tx.clone();
    let on_error = io.on_error.clone();
    std::thread::spawn(move || {
        let mut snippets = Vec::new();
        let mut matcher = Matcher::new(vec![]);
        let mut settings = Settings::default();
        let mut excluded = is_excluded(&settings);
        for msg in rx {
            match msg {
                Msg::Reload(s, st) => {
                    snippets = s;
                    matcher = matcher_for(&snippets);
                    settings = st;
                    excluded = is_excluded(&settings);
                }
                Msg::Focus => {
                    excluded = is_excluded(&settings);
                    matcher = matcher_for(&snippets); // starts empty, so this also resets
                    (io.on_focus)();
                }
                Msg::Key(_) | Msg::Hotkey(_) | Msg::Typed(_)
                    if excluded || paused.load(Ordering::Relaxed) =>
                {
                    matcher.feed(KeyEvent::Reset);
                }
                Msg::Key(k) => {
                    if let Some(fire) = matcher.feed(k) {
                        // No selection for snippets: the trigger was just typed, and a Ctrl+C
                        // in a terminal would interrupt the running program.
                        let e = expand(&fire.replace, &ctx(&io, &|| None));
                        let mut out = e.out;
                        let mut left = e.cursor_back.unwrap_or(0);
                        if let Some(c) = fire.suffix {
                            out.push(Out::Text(c.to_string()));
                            if e.cursor_back.is_some() {
                                left += 1;
                            }
                        }
                        platform::send(fire.erase, &out, left);
                    }
                }
                Msg::Hotkey(action) => {
                    platform::wait_modifiers_released(Duration::from_secs(1));
                    matcher.feed(KeyEvent::Reset);
                    let result = match action {
                        Action::Replace(t) => {
                            let e = expand(&t, &ctx(&io, &platform::copy_selection));
                            platform::send(0, &e.out, e.cursor_back.unwrap_or(0));
                            Ok(())
                        }
                        Action::Open {
                            target,
                            follow_links,
                        } => {
                            let target = if follow_links {
                                // Copy once: the selection decides the target and may fill it.
                                let sel = platform::copy_selection();
                                match sel.as_deref().map(str::trim).filter(|s| is_web_link(s)) {
                                    Some(link) => link.to_string(),
                                    None => expand(&target, &ctx(&io, &|| sel.clone())).text(),
                                }
                            } else {
                                expand(&target, &ctx(&io, &platform::copy_selection)).text()
                            };
                            open_allowed(&target).and_then(|()| platform::open(target.trim()))
                        }
                        Action::Run(cmd) => {
                            let selection = platform::copy_selection().unwrap_or_default();
                            let (me, dir, on_error) =
                                (me.clone(), io.dir.clone(), on_error.clone());
                            std::thread::spawn(move || match run(&cmd, &selection, &dir) {
                                Ok(out) if !out.is_empty() => {
                                    let _ = me.send(Msg::Typed(out));
                                }
                                Ok(_) => {}
                                Err(e) => on_error(e),
                            });
                            Ok(())
                        }
                    };
                    if let Err(e) = result {
                        on_error(e);
                    }
                }
                Msg::Typed(text) => platform::send(0, &[Out::Text(text)], 0),
            }
        }
    });
    tx
}

fn ctx<'a>(io: &'a Io, selection: &'a dyn Fn() -> Option<String>) -> Ctx<'a> {
    Ctx {
        now: chrono::Local::now(),
        clipboard: &*io.clipboard,
        selection,
    }
}

/// Runs `cmd` through the shell with the selection on stdin (and in `KEYSENSE_SELECTION`).
/// Returns stdout without the trailing newline; a non-zero exit or timeout is an error.
pub fn run(cmd: &str, selection: &str, dir: &PathBuf) -> Result<String, String> {
    let mut c = shell(cmd);
    c.current_dir(dir)
        .env("KEYSENSE_SELECTION", selection)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("`{cmd}`: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(selection.as_bytes()); // a script may ignore stdin; that's fine
    }
    // Drain pipes on threads so a chatty script can't block on a full pipe.
    let drain = |p: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut p) = p {
                let _ = p.read_to_end(&mut s);
            }
            String::from_utf8_lossy(&s).into_owned()
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > RUN_TIMEOUT {
            let _ = child.kill();
            return Err(format!(
                "`{cmd}` took longer than {}s and was stopped",
                RUN_TIMEOUT.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if !status.success() {
        let detail = err.trim();
        return Err(format!(
            "`{cmd}` failed ({status}){}{detail}",
            if detail.is_empty() { "" } else { ": " }
        ));
    }
    Ok(out.trim_end_matches(['\r', '\n']).to_owned())
}

#[cfg(windows)]
fn shell(cmd: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = Command::new("cmd");
    // raw_arg: hand the line to cmd exactly as written (quotes, pipes and all).
    c.arg("/D")
        .arg("/S")
        .arg("/C")
        .raw_arg(format!("\"{cmd}\""))
        .creation_flags(CREATE_NO_WINDOW);
    c
}

/// A matcher over the snippets allowed in the app in front (`only_in`).
fn matcher_for(snippets: &[Snippet]) -> Matcher {
    let exe = platform::foreground_exe().unwrap_or_default();
    Matcher::new(
        snippets
            .iter()
            .filter(|s| active_in(&s.only_in, &exe))
            .cloned()
            .collect(),
    )
}

fn is_excluded(settings: &Settings) -> bool {
    // Never expand inside KeySense itself, or typing a trigger into the editor would replace it.
    if platform::foreground_pid() == std::process::id() {
        return true;
    }
    if settings.exclude.is_empty() {
        return false;
    }
    platform::foreground_exe().is_some_and(|exe| {
        settings
            .exclude
            .iter()
            .any(|x| x.eq_ignore_ascii_case(&exe))
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::run;

    fn dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }

    #[test]
    fn run_passes_selection_and_returns_stdout() {
        assert_eq!(run("echo hello", "", &dir()).unwrap(), "hello");
        // stdin carries the selection; `more` echoes it back.
        assert_eq!(
            run("more", "selected text", &dir()).unwrap(),
            "selected text"
        );
        assert_eq!(
            run("echo %KEYSENSE_SELECTION%", "via env", &dir()).unwrap(),
            "via env"
        );
        // Pipes and quotes reach cmd intact.
        assert_eq!(
            run("echo \"a b\" | findstr a", "", &dir()).unwrap(),
            "\"a b\" "
        );
    }

    #[test]
    fn run_reports_failures() {
        let e = run("echo oops 1>&2 & exit /b 3", "", &dir()).unwrap_err();
        assert!(e.contains("oops"), "{e}");
        assert!(run("this-command-does-not-exist-ks", "", &dir()).is_err());
    }
}
