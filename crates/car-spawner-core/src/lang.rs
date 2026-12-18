//! Language selection shared by the DLL overlay and the injector GUI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Ru,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::Ru => "ru",
            Language::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "ru" | "russian" | "рус" | "русский" => Some(Language::Ru),
            "en" | "eng" | "english" | "англ" | "английский" => Some(Language::En),
            _ => None,
        }
    }

    /// Resolves `[Settings] Language` (`auto`, `ru` or `en`).
    /// `auto` picks Russian for a Russian Windows UI and English for everything else.
    pub fn from_setting(setting: &str, system_lang_id: u16) -> Self {
        match setting.trim().to_ascii_lowercase().as_str() {
            "ru" | "russian" => Language::Ru,
            "en" | "english" => Language::En,
            _ => {
                if system_lang_id == 0x0419 {
                    Language::Ru
                } else {
                    Language::En
                }
            }
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Language::Ru => 0,
            Language::En => 1,
        }
    }

    pub fn from_index(index: u8) -> Self {
        if index == 0 {
            Language::Ru
        } else {
            Language::En
        }
    }
}

/// Normalises a user-supplied language value to the three values stored in the INI.
pub fn normalize_language_setting(input: &str) -> &'static str {
    match input.trim().to_ascii_lowercase().as_str() {
        "ru" | "russian" | "рус" | "русский" => "ru",
        "en" | "eng" | "english" | "англ" | "английский" => "en",
        _ => "auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_language_setting() {
        assert_eq!(Language::from_setting("ru", 0x0409), Language::Ru);
        assert_eq!(Language::from_setting("EN", 0x0419), Language::En);
        assert_eq!(Language::from_setting("auto", 0x0419), Language::Ru);
        assert_eq!(Language::from_setting("auto", 0x0409), Language::En);
        assert_eq!(normalize_language_setting(" English "), "en");
        assert_eq!(normalize_language_setting("nonsense"), "auto");
    }
}
