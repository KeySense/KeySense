//! Pure variable expansion: `{date}`, `{time}`, `{clipboard}`, `{cursor}`, `{{` / `}}` escapes.

use chrono::{DateTime, Local};
use std::fmt::Write;

#[derive(Debug, PartialEq)]
pub struct Expanded {
    pub text: String,
    /// Left-arrow presses needed after typing to land on `{cursor}`, if present.
    pub cursor_back: Option<usize>,
}

/// Unknown variables and invalid date formats are left in the text verbatim, so mistakes stay visible.
pub fn expand(
    template: &str,
    now: &DateTime<Local>,
    clipboard: &dyn Fn() -> Option<String>,
) -> Expanded {
    let mut out = String::new();
    let mut cursor = None;
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(r) = tail.strip_prefix("{{") {
            out.push('{');
            rest = r;
            continue;
        }
        if let Some(r) = tail.strip_prefix('}') {
            // "}}" and a lone "}" both mean a literal brace.
            out.push('}');
            rest = r.strip_prefix('}').unwrap_or(r);
            continue;
        }
        let Some(j) = tail.find('}') else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let inner = &tail[1..j];
        let (name, arg) = inner
            .split_once(':')
            .map_or((inner, None), |(n, a)| (n, Some(a)));
        match (name, arg) {
            ("cursor", None) => cursor = Some(out.chars().count()),
            ("clipboard", None) => out.push_str(&clipboard().unwrap_or_default()),
            ("date", _) | ("time", _) => {
                let fmt = arg.unwrap_or(if name == "date" { "%Y-%m-%d" } else { "%H:%M" });
                let mut s = String::new();
                // write! surfaces bad format strings as Err instead of panicking like to_string().
                match write!(s, "{}", now.format(fmt)) {
                    Ok(()) => out.push_str(&s),
                    Err(_) => out.push_str(&tail[..=j]),
                }
            }
            _ => out.push_str(&tail[..=j]),
        }
        rest = &tail[j + 1..];
    }
    out.push_str(rest);
    let out = out.replace('\r', "");
    let cursor_back = cursor.map(|c| out.chars().count() - c);
    Expanded {
        text: out,
        cursor_back,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 28, 9, 5, 0).unwrap()
    }

    fn ex(t: &str) -> Expanded {
        expand(t, &now(), &|| Some("CLIP".into()))
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(ex("good game").text, "good game");
        assert_eq!(ex("good game").cursor_back, None);
    }

    #[test]
    fn date_time_defaults_and_formats() {
        assert_eq!(ex("{date}").text, "2026-11-28");
        assert_eq!(ex("{time}").text, "09:05");
        assert_eq!(ex("{date:%d/%m/%Y} {time:%Hh}").text, "28/11/2026 09h");
    }

    #[test]
    fn clipboard_and_empty_clipboard() {
        assert_eq!(ex("[{clipboard}]").text, "[CLIP]");
        assert_eq!(expand("[{clipboard}]", &now(), &|| None).text, "[]");
    }

    #[test]
    fn cursor_offset_counts_chars_after_it() {
        let e = ex("Olá {cursor}, até já");
        assert_eq!(e.text, "Olá , até já");
        assert_eq!(e.cursor_back, Some(8));
    }

    #[test]
    fn escapes_and_unknowns_stay_literal() {
        assert_eq!(ex("{{date}}").text, "{date}");
        assert_eq!(ex("{nope}").text, "{nope}");
        assert_eq!(ex("a } b { c").text, "a } b { c");
        assert_eq!(ex("{date:%Q}").text, "{date:%Q}");
    }

    #[test]
    fn crlf_is_normalized() {
        assert_eq!(ex("a\r\nb").text, "a\nb");
    }
}
