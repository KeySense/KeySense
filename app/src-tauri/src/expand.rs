//! Pure variable expansion. Turns a template into text and key presses:
//! `{date}`, `{time}`, `{clipboard}`, `{selection}`, `{cursor}`, `{key:...}`,
//! filters like `{selection:trim|url}`, and `{{` / `}}` escapes.

use crate::keys::{self, Combo};
use chrono::{DateTime, Local};
use std::cell::OnceCell;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Text(String),
    Key(Combo),
}

#[derive(Debug, PartialEq)]
pub struct Expanded {
    pub out: Vec<Out>,
    /// Left-arrow presses needed after typing to land on `{cursor}`, if present.
    /// Counts text after the cursor; put `{cursor}` after any `{key:...}`.
    pub cursor_back: Option<usize>,
}

impl Expanded {
    /// The typed text without key presses, for previews and for `open:` targets.
    pub fn text(&self) -> String {
        self.out
            .iter()
            .filter_map(|o| match o {
                Out::Text(t) => Some(t.as_str()),
                Out::Key(_) => None,
            })
            .collect()
    }
}

/// Inputs a template can read. Providers are only called if the template uses them.
pub struct Ctx<'a> {
    pub now: DateTime<Local>,
    pub clipboard: &'a dyn Fn() -> Option<String>,
    /// Captures the selected text (a Ctrl+C round-trip), so it runs at most once per expansion.
    pub selection: &'a dyn Fn() -> Option<String>,
}

/// Unknown variables, filters and invalid date formats are left in the text verbatim,
/// so mistakes stay visible.
pub fn expand(template: &str, ctx: &Ctx) -> Expanded {
    let selection = OnceCell::new();
    let mut out: Vec<Out> = Vec::new();
    let mut text = String::new();
    let mut typed = 0usize; // chars already flushed into `out`
    let mut cursor = None;
    let mut rest = template;

    let flush = |text: &mut String, out: &mut Vec<Out>, typed: &mut usize| {
        if !text.is_empty() {
            let t = std::mem::take(text).replace('\r', "");
            *typed += t.chars().count();
            out.push(Out::Text(t));
        }
    };

    while let Some(i) = rest.find(['{', '}']) {
        text.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(r) = tail.strip_prefix("{{") {
            text.push('{');
            rest = r;
            continue;
        }
        if let Some(r) = tail.strip_prefix('}') {
            // "}}" and a lone "}" both mean a literal brace.
            text.push('}');
            rest = r.strip_prefix('}').unwrap_or(r);
            continue;
        }
        let Some(j) = tail.find('}') else {
            text.push_str(tail);
            rest = "";
            break;
        };
        let literal = &tail[..=j];
        let inner = &tail[1..j];
        let (name, arg) = inner
            .split_once(':')
            .map_or((inner, None), |(n, a)| (n, Some(a)));
        match name {
            "cursor" if arg.is_none() => {
                cursor = Some(typed + text.replace('\r', "").chars().count())
            }
            "key" => match arg.map(keys::parse) {
                Some(Ok(combo)) => {
                    flush(&mut text, &mut out, &mut typed);
                    out.push(Out::Key(combo));
                }
                _ => text.push_str(literal),
            },
            "clipboard" | "selection" => {
                let value = if name == "clipboard" {
                    (ctx.clipboard)()
                } else {
                    selection.get_or_init(|| (ctx.selection)()).clone()
                };
                match apply_filters(value.unwrap_or_default(), arg) {
                    Some(v) => text.push_str(&v),
                    None => text.push_str(literal),
                }
            }
            "date" | "time" => {
                let fmt = arg.unwrap_or(if name == "date" { "%Y-%m-%d" } else { "%H:%M" });
                let mut s = String::new();
                // write! surfaces bad format strings as Err instead of panicking like to_string().
                match write!(s, "{}", ctx.now.format(fmt)) {
                    Ok(()) => text.push_str(&s),
                    Err(_) => text.push_str(literal),
                }
            }
            _ => text.push_str(literal),
        }
        rest = &tail[j + 1..];
    }
    text.push_str(rest);
    flush(&mut text, &mut out, &mut typed);
    Expanded {
        cursor_back: cursor.map(|c| typed - c),
        out,
    }
}

/// `trim|url` -> applies each filter in order. None if any filter is unknown.
fn apply_filters(mut v: String, filters: Option<&str>) -> Option<String> {
    for f in filters.into_iter().flat_map(|f| f.split('|')) {
        v = match f.trim() {
            "upper" => v.to_uppercase(),
            "lower" => v.to_lowercase(),
            "trim" => v.trim().to_owned(),
            "url" => url_encode(&v),
            _ => return None,
        };
    }
    Some(v)
}

/// Percent-encodes everything except RFC 3986 unreserved characters.
fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// Names a template uses that the expander doesn't know, for config validation.
pub fn unknown_keys(template: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let mut rest = template;
    while let Some(i) = rest.find("{key:") {
        let tail = &rest[i + 5..];
        let Some(j) = tail.find('}') else { break };
        if let Err(e) = keys::parse(&tail[..j]) {
            bad.push(e);
        }
        rest = &tail[j..];
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::cell::Cell;

    fn ctx<'a>(sel: &'a dyn Fn() -> Option<String>) -> Ctx<'a> {
        Ctx {
            now: Local.with_ymd_and_hms(2026, 11, 28, 9, 5, 0).unwrap(),
            clipboard: &|| Some("CLIP".into()),
            selection: sel,
        }
    }

    fn ex(t: &str) -> Expanded {
        expand(t, &ctx(&|| Some("  Olá Mundo & co ".into())))
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(ex("good game").text(), "good game");
        assert_eq!(ex("good game").cursor_back, None);
        assert_eq!(ex("").out, vec![]);
    }

    #[test]
    fn date_time_defaults_and_formats() {
        assert_eq!(ex("{date}").text(), "2026-11-28");
        assert_eq!(ex("{time}").text(), "09:05");
        assert_eq!(ex("{date:%d/%m/%Y} {time:%Hh}").text(), "28/11/2026 09h");
    }

    #[test]
    fn clipboard_and_empty_clipboard() {
        assert_eq!(ex("[{clipboard}]").text(), "[CLIP]");
        let c = Ctx {
            clipboard: &|| None,
            ..ctx(&|| None)
        };
        assert_eq!(expand("[{clipboard}]", &c).text(), "[]");
    }

    #[test]
    fn selection_with_filters() {
        assert_eq!(ex("{selection}").text(), "  Olá Mundo & co ");
        assert_eq!(ex("{selection:trim|upper}").text(), "OLÁ MUNDO & CO");
        assert_eq!(
            ex("q={selection:trim|url}").text(),
            "q=Ol%C3%A1%20Mundo%20%26%20co"
        );
        assert_eq!(ex("{clipboard:lower}").text(), "clip");
        assert_eq!(ex("{selection:shout}").text(), "{selection:shout}");
    }

    #[test]
    fn selection_is_captured_once() {
        let calls = Cell::new(0);
        let sel = || {
            calls.set(calls.get() + 1);
            Some("x".into())
        };
        assert_eq!(
            expand("{selection}-{selection:upper}", &ctx(&sel)).text(),
            "x-X"
        );
        assert_eq!(calls.get(), 1);
        expand("no selection here", &ctx(&sel));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn key_presses_split_the_text() {
        let e = ex("Hi{key:enter}there{key:ctrl+s}");
        assert_eq!(e.out.len(), 4);
        assert_eq!(e.out[0], Out::Text("Hi".into()));
        assert!(matches!(&e.out[1], Out::Key(c) if c.vk == 0x0D));
        assert!(matches!(&e.out[3], Out::Key(c) if c.mods == vec![keys::VK_CONTROL]));
        assert_eq!(ex("{key:banana}").text(), "{key:banana}");
    }

    #[test]
    fn cursor_offset_counts_chars_after_it() {
        let e = ex("Olá {cursor}, até já");
        assert_eq!(e.text(), "Olá , até já");
        assert_eq!(e.cursor_back, Some(8));
        assert_eq!(ex("a{key:tab}b{cursor}cd").cursor_back, Some(2));
    }

    #[test]
    fn escapes_and_unknowns_stay_literal() {
        assert_eq!(ex("{{date}}").text(), "{date}");
        assert_eq!(ex("{nope}").text(), "{nope}");
        assert_eq!(ex("a } b { c").text(), "a } b { c");
        assert_eq!(ex("{date:%Q}").text(), "{date:%Q}");
    }

    #[test]
    fn crlf_is_normalized() {
        assert_eq!(ex("a\r\nb").text(), "a\nb");
    }

    #[test]
    fn unknown_keys_are_reported() {
        assert!(unknown_keys("{key:enter} {key:ctrl+s}").is_empty());
        assert_eq!(unknown_keys("x {key:banana} y").len(), 1);
    }
}
