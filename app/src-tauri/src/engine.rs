//! Engine thread: hook events -> matcher -> expand -> inject.

use crate::config::{Settings, Snippet};
use crate::expand::expand;
use crate::matcher::{KeyEvent, Matcher};
use crate::platform;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;

pub enum Msg {
    Key(KeyEvent),
    /// Foreground window changed.
    Focus,
    Reload(Vec<Snippet>, Settings),
}

pub type Clipboard = Box<dyn Fn() -> Option<String> + Send>;

pub fn spawn(
    snippets: Vec<Snippet>,
    settings: Settings,
    paused: Arc<AtomicBool>,
    clipboard: Clipboard,
) -> Sender<Msg> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut matcher = Matcher::new(snippets);
        let mut settings = settings;
        let mut excluded = is_excluded(&settings);
        for msg in rx {
            match msg {
                Msg::Reload(s, st) => {
                    matcher = Matcher::new(s);
                    settings = st;
                    excluded = is_excluded(&settings);
                }
                Msg::Focus => {
                    excluded = is_excluded(&settings);
                    matcher.feed(KeyEvent::Reset);
                }
                Msg::Key(_) if excluded || paused.load(Ordering::Relaxed) => {
                    matcher.feed(KeyEvent::Reset);
                }
                Msg::Key(k) => {
                    let Some(fire) = matcher.feed(k) else {
                        continue;
                    };
                    let e = expand(&fire.replace, &chrono::Local::now(), &*clipboard);
                    let mut text = e.text;
                    let mut left = e.cursor_back.unwrap_or(0);
                    if let Some(c) = fire.suffix {
                        text.push(c);
                        if e.cursor_back.is_some() {
                            left += 1;
                        }
                    }
                    platform::send(fire.erase, &text, left);
                }
            }
        }
    });
    tx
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
