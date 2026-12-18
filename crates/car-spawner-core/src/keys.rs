//! Human-readable hotkey names (F7, Insert, Num 5, ...) for the INI file.

const VK_F1: u16 = 0x70;
const VK_F24: u16 = 0x87;
const VK_NUMPAD0: u16 = 0x60;
const VK_NUMPAD9: u16 = 0x69;

pub const VK_BACK: u16 = 0x08;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_PRIOR: u16 = 0x21;
pub const VK_NEXT: u16 = 0x22;
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_INSERT: u16 = 0x2D;
pub const VK_DELETE: u16 = 0x2E;
pub const VK_MULTIPLY: u16 = 0x6A;
pub const VK_ADD: u16 = 0x6B;
pub const VK_SUBTRACT: u16 = 0x6D;
pub const VK_DIVIDE: u16 = 0x6F;

/// Parses a key name from the INI. Returns `fallback` for unknown text and `0` for `NONE`.
pub fn parse_key_name(raw: &str, fallback: u16) -> u16 {
    let name: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_uppercase())
        .collect();

    if let Some(num) = name.strip_prefix('F') {
        if let Ok(f) = num.parse::<u16>() {
            if (1..=24).contains(&f) {
                return VK_F1 + f - 1;
            }
        }
    }

    match name.as_str() {
        "INSERT" | "INS" => return VK_INSERT,
        "HOME" => return VK_HOME,
        "END" => return VK_END,
        "DELETE" | "DEL" => return VK_DELETE,
        "PAGEUP" | "PGUP" => return VK_PRIOR,
        "PAGEDOWN" | "PGDN" => return VK_NEXT,
        "MULTIPLY" | "NUM*" => return VK_MULTIPLY,
        "DIVIDE" | "NUM/" => return VK_DIVIDE,
        "SUBTRACT" | "NUM-" => return VK_SUBTRACT,
        "ADD" | "NUM+" => return VK_ADD,
        "NONE" | "OFF" => return 0,
        _ => {}
    }

    if let Some(digit) = name.strip_prefix("NUM") {
        if digit.len() == 1 {
            if let Some(d) = digit.chars().next().and_then(|c| c.to_digit(10)) {
                return VK_NUMPAD0 + d as u16;
            }
        }
    }

    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return c as u16;
        }
    }

    fallback
}

/// Formats a virtual-key code for display and for writing defaults back to the INI.
pub fn key_name(vk: u16) -> String {
    if vk == 0 {
        return "NONE".to_string();
    }
    if (VK_F1..=VK_F24).contains(&vk) {
        return format!("F{}", vk - VK_F1 + 1);
    }
    if (VK_NUMPAD0..=VK_NUMPAD9).contains(&vk) {
        return format!("NUM{}", vk - VK_NUMPAD0);
    }
    match vk {
        VK_ADD => return "ADD".to_string(),
        VK_SUBTRACT => return "SUBTRACT".to_string(),
        VK_MULTIPLY => return "MULTIPLY".to_string(),
        VK_DIVIDE => return "DIVIDE".to_string(),
        VK_INSERT => return "INSERT".to_string(),
        VK_HOME => return "HOME".to_string(),
        VK_END => return "END".to_string(),
        VK_DELETE => return "DELETE".to_string(),
        VK_PRIOR => return "PAGEUP".to_string(),
        VK_NEXT => return "PAGEDOWN".to_string(),
        _ => {}
    }
    if vk <= u8::MAX as u16 && (vk as u8).is_ascii_alphanumeric() {
        return ((vk as u8) as char).to_string();
    }
    format!("0x{vk:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_keys() {
        assert_eq!(parse_key_name("F7", 0), 0x76);
        assert_eq!(parse_key_name(" f12 ", 0), 0x7B);
        assert_eq!(parse_key_name("Insert", 0), VK_INSERT);
        assert_eq!(parse_key_name("Num5", 0), 0x65);
        assert_eq!(parse_key_name("ADD", 0), VK_ADD);
        assert_eq!(parse_key_name("none", 0x76), 0);
        assert_eq!(parse_key_name("garbage", 0x76), 0x76);
        assert_eq!(key_name(0x76), "F7");
        assert_eq!(key_name(VK_INSERT), "INSERT");
        assert_eq!(key_name(0x65), "NUM5");
        assert_eq!(key_name(b'K' as u16), "K");
    }
}
