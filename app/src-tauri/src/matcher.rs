//! Pure trigger matching: key events in, "fire this snippet" out. No OS calls.

use crate::config::Snippet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEvent {
    /// A character the user typed (Enter arrives as '\n', Tab as '\t').
    Char(char),
    Backspace,
    /// Caret moved, focus changed, shortcut pressed: forget what we saw.
    Reset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fire {
    /// Characters to erase before typing (trigger, plus the separator in word mode).
    pub erase: usize,
    /// Raw replacement template (variables not yet expanded).
    pub replace: String,
    /// Separator to retype after the replacement (word mode only).
    pub suffix: Option<char>,
}

pub struct Matcher {
    snippets: Vec<(Vec<char>, Snippet)>,
    buf: Vec<char>,
    cap: usize,
    /// True when whatever precedes `buf[0]` is a word boundary.
    clean_start: bool,
}

pub fn is_separator(c: char) -> bool {
    !c.is_alphanumeric()
}

impl Matcher {
    pub fn new(snippets: Vec<Snippet>) -> Self {
        let snippets: Vec<_> = snippets
            .into_iter()
            .filter(|s| !s.trigger.is_empty())
            .map(|s| (s.trigger.chars().collect::<Vec<_>>(), s))
            .collect();
        // +2: one char of left context for the boundary check, one for the separator.
        let cap = snippets.iter().map(|(t, _)| t.len()).max().unwrap_or(0) + 2;
        Self {
            snippets,
            buf: Vec::new(),
            cap,
            clean_start: true,
        }
    }

    pub fn feed(&mut self, ev: KeyEvent) -> Option<Fire> {
        match ev {
            KeyEvent::Reset => {
                self.buf.clear();
                self.clean_start = true;
                None
            }
            KeyEvent::Backspace => {
                if self.buf.pop().is_none() {
                    self.clean_start = false;
                }
                None
            }
            KeyEvent::Char(c) => {
                self.buf.push(c);
                if self.buf.len() > self.cap {
                    let dropped = self.buf.remove(0);
                    self.clean_start = is_separator(dropped);
                }
                let fire = self.find(c)?;
                self.buf.clear();
                self.clean_start = match fire.suffix {
                    Some(_) => true,
                    None => fire.replace.chars().last().is_none_or(is_separator),
                };
                Some(fire)
            }
        }
    }

    fn find(&self, c: char) -> Option<Fire> {
        let n = self.buf.len();
        let mut best: Option<(&Snippet, usize)> = None;
        for (t, s) in &self.snippets {
            let end = if !s.word {
                n
            } else if is_separator(c) {
                n - 1
            } else {
                continue;
            };
            if end < t.len() || self.buf[end - t.len()..end] != t[..] {
                continue;
            }
            // Triggers starting with a letter/digit must start a word (`gg` never fires in `eggs`);
            // symbol-prefixed triggers like `;sig` fire anywhere.
            let start = end - t.len();
            if !is_separator(t[0]) {
                let boundary = match start {
                    0 => self.clean_start,
                    _ => is_separator(self.buf[start - 1]),
                };
                if !boundary {
                    continue;
                }
            }
            if best.is_none_or(|(_, len)| t.len() > len) {
                best = Some((s, t.len()));
            }
        }
        best.map(|(s, len)| Fire {
            erase: len + usize::from(s.word),
            replace: s.replace.clone(),
            suffix: s.word.then_some(c),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyEvent::*;

    fn snip(trigger: &str, replace: &str, word: bool) -> Snippet {
        Snippet {
            trigger: trigger.into(),
            replace: replace.into(),
            word,
            ..Default::default()
        }
    }

    fn type_str(m: &mut Matcher, s: &str) -> Vec<Fire> {
        s.chars().filter_map(|c| m.feed(Char(c))).collect()
    }

    #[test]
    fn instant_is_default_and_fires_on_last_trigger_char() {
        let mut m = Matcher::new(vec![snip("gg", "good game", false)]);
        assert_eq!(type_str(&mut m, "g"), vec![]);
        assert_eq!(
            m.feed(Char('g')),
            Some(Fire {
                erase: 2,
                replace: "good game".into(),
                suffix: None
            })
        );
    }

    #[test]
    fn letter_triggers_require_word_start() {
        let mut m = Matcher::new(vec![snip("gg", "x", false)]);
        assert!(type_str(&mut m, "eggs ").is_empty());
        assert_eq!(type_str(&mut m, " gg").len(), 1);
        assert_eq!(type_str(&mut m, "(gg").len(), 1);
    }

    #[test]
    fn symbol_triggers_fire_anywhere() {
        let mut m = Matcher::new(vec![snip(";now", "NOW", false)]);
        let f = type_str(&mut m, "a;now");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].erase, 4);
    }

    #[test]
    fn word_mode_waits_for_separator_and_keeps_it() {
        let mut m = Matcher::new(vec![snip("gg", "good game", true)]);
        assert!(type_str(&mut m, "gg").is_empty());
        assert_eq!(
            m.feed(Char(' ')),
            Some(Fire {
                erase: 3,
                replace: "good game".into(),
                suffix: Some(' ')
            })
        );
        assert!(type_str(&mut m, "ggwp ").is_empty());
        assert!(type_str(&mut m, "eggs ").is_empty());
    }

    #[test]
    fn enter_and_tab_are_separators() {
        let mut m = Matcher::new(vec![snip("gg", "x", true)]);
        assert_eq!(type_str(&mut m, "gg\n")[0].suffix, Some('\n'));
        assert_eq!(type_str(&mut m, "gg\t")[0].suffix, Some('\t'));
    }

    #[test]
    fn backspace_edits_buffer() {
        let mut m = Matcher::new(vec![snip("gg", "x", false)]);
        type_str(&mut m, "gx");
        m.feed(Backspace);
        assert_eq!(type_str(&mut m, "g").len(), 1);
    }

    #[test]
    fn backspace_past_start_loses_boundary() {
        let mut m = Matcher::new(vec![snip("gg", "x", false)]);
        m.feed(Backspace); // deleted something we never saw, could be a letter
        assert!(type_str(&mut m, "gg").is_empty());
    }

    #[test]
    fn reset_clears_and_restores_boundary() {
        let mut m = Matcher::new(vec![snip("gg", "x", false)]);
        type_str(&mut m, "ag");
        m.feed(Reset);
        assert_eq!(type_str(&mut m, "gg").len(), 1);
    }

    #[test]
    fn longest_trigger_wins() {
        let mut m = Matcher::new(vec![snip("gg", "a", true), snip("xgg", "b", true)]);
        assert_eq!(type_str(&mut m, "xgg ")[0].replace, "b");
        let mut m = Matcher::new(vec![snip(";g", "a", false), snip(";gg", "b", false)]);
        assert_eq!(type_str(&mut m, ";g")[0].replace, "a"); // instant: first complete match wins
    }

    #[test]
    fn multibyte_triggers_count_chars() {
        let mut m = Matcher::new(vec![snip("ção", "ok", true)]);
        assert_eq!(type_str(&mut m, "ção ")[0].erase, 4);
    }

    #[test]
    fn long_typing_truncates_buffer_without_false_boundary() {
        let mut m = Matcher::new(vec![snip("gg", "x", false)]);
        assert!(type_str(&mut m, "aaaaaaaagg").is_empty());
        assert_eq!(type_str(&mut m, "aaaaaaa gg").len(), 1);
    }

    #[test]
    fn no_snippets_never_fires_or_panics() {
        let mut m = Matcher::new(vec![]);
        assert!(type_str(&mut m, "anything at all ").is_empty());
        m.feed(Backspace);
    }

    #[test]
    fn instant_expansion_ending_in_letter_is_not_a_boundary() {
        let mut m = Matcher::new(vec![snip(";x", "abc", false), snip("gg", "y", false)]);
        type_str(&mut m, ";x");
        assert!(type_str(&mut m, "gg").is_empty());
    }
}
