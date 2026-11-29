//! Pure parsing of key combos like `ctrl+s` or `enter` into Windows virtual-key codes.
//! Shared by `{key:...}` in templates and by config validation; no OS calls.

/// Virtual-key codes (stable Win32 values) for the modifiers we press around a key.
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_LWIN: u16 = 0x5B;

#[derive(Debug, Clone, PartialEq)]
pub struct Combo {
    /// Modifier virtual keys, pressed in order and released in reverse.
    pub mods: Vec<u16>,
    pub vk: u16,
    /// Navigation keys need the extended-key flag or some apps read them as numpad keys.
    pub extended: bool,
}

/// Parses `ctrl+shift+t`, `enter`, `f5`, `a`. Case-insensitive.
pub fn parse(s: &str) -> Result<Combo, String> {
    let parts: Vec<String> = s.split('+').map(|p| p.trim().to_lowercase()).collect();
    let (key, mod_names) = parts.split_last().ok_or("empty key")?;
    let mut mods = Vec::new();
    for m in mod_names {
        mods.push(match m.as_str() {
            "ctrl" | "control" => VK_CONTROL,
            "alt" => VK_MENU,
            "shift" => VK_SHIFT,
            "win" | "super" => VK_LWIN,
            other => return Err(format!("unknown modifier `{other}` in `{s}`")),
        });
    }
    let (vk, extended) = named(key).ok_or_else(|| format!("unknown key `{key}` in `{s}`"))?;
    Ok(Combo { mods, vk, extended })
}

fn named(key: &str) -> Option<(u16, bool)> {
    let b = key.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return Some((b[0].to_ascii_uppercase() as u16, false)); // VK for A-Z / 0-9 equals ASCII
    }
    if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then_some((0x6F + n, false)); // F1 = 0x70
    }
    Some(match key {
        "enter" | "return" => (0x0D, false),
        "tab" => (0x09, false),
        "esc" | "escape" => (0x1B, false),
        "space" => (0x20, false),
        "backspace" => (0x08, false),
        "delete" | "del" => (0x2E, true),
        "insert" => (0x2D, true),
        "home" => (0x24, true),
        "end" => (0x23, true),
        "pageup" => (0x21, true),
        "pagedown" => (0x22, true),
        "left" => (0x25, true),
        "up" => (0x26, true),
        "right" => (0x27, true),
        "down" => (0x28, true),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_combos() {
        assert_eq!(
            parse("ctrl+s").unwrap(),
            Combo {
                mods: vec![VK_CONTROL],
                vk: b'S' as u16,
                extended: false
            }
        );
        assert_eq!(parse("Enter").unwrap().vk, 0x0D);
        assert_eq!(
            parse("ctrl+shift+F5").unwrap().mods,
            vec![VK_CONTROL, VK_SHIFT]
        );
        assert_eq!(parse("f5").unwrap().vk, 0x74);
        assert!(parse("left").unwrap().extended);
        assert_eq!(parse("alt+1").unwrap().vk, b'1' as u16);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("").is_err());
        assert!(parse("ctrl+").is_err());
        assert!(parse("hyper+a").is_err());
        assert!(parse("f25").is_err());
        assert!(parse("ctrl+banana").is_err());
    }
}
