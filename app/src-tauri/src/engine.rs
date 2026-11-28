//! Engine thread: hook events -> matcher -> expand -> inject.

use crate::config::{Settings, Snippet};
use crate::expand::expand;
use crate::matcher::{KeyEvent, Matcher};
use crate::platform;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

pub enum Msg {
    Key(KeyEvent),
    /// Foreground window changed.
    Focus,
    Reload(Vec<Snippet>, Settings),
    /// A hotkey fired: type this template at the caret.
    Type(String),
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
                Msg::Key(_) | Msg::Type(_) if excluded || paused.load(Ordering::Relaxed) => {
                    matcher.feed(KeyEvent::Reset);
                }
                Msg::Key(k) => {
                    if let Some(fire) = matcher.feed(k) {
                        type_template(&fire.replace, fire.erase, fire.suffix, &clipboard);
                    }
                }
                Msg::Type(template) => {
                    platform::wait_modifiers_released(Duration::from_secs(1));
                    matcher.feed(KeyEvent::Reset);
                    type_template(&template, 0, None, &clipboard);
                }
            }
        }
    });
    tx
}

/// Erases `erase` chars, types the expanded template plus `suffix`, and places the caret.
fn type_template(template: &str, erase: usize, suffix: Option<char>, clipboard: &Clipboard) {
    let e = expand(template, &chrono::Local::now(), &**clipboard);
    let mut text = e.text;
    let mut left = e.cursor_back.unwrap_or(0);
    if let Some(c) = suffix {
        text.push(c);
        if e.cursor_back.is_some() {
            left += 1;
        }
    }
    platform::send(erase, &text, left);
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
