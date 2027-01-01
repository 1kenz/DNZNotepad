//! The chosen interface language.
use serde::{Deserialize, Serialize};

const LENGTH: usize = 12;

/// A language code such as `de` or `zh-Hans`, `system` or `custom`. It stays small
/// and copyable, and keeps a code that only a newer version knows.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Interface([u8; LENGTH]);

impl Interface {
    pub const SYSTEM: Self = Self::parse("system").unwrap();
    pub const ENGLISH: Self = Self::parse("en").unwrap();
    pub const TURKISH: Self = Self::parse("tr").unwrap();
    pub const CUSTOM: Self = Self::parse("custom").unwrap();

    /// Codes are short ASCII words. Anything else becomes `system`.
    pub fn new(code: &str) -> Self {
        Self::parse(code).unwrap_or(Self::SYSTEM)
    }

    const fn parse(code: &str) -> Option<Self> {
        let code = code.as_bytes();
        if code.is_empty() || code.len() > LENGTH {
            return None;
        }
        let mut out = [0; LENGTH];
        let mut i = 0;
        while i < code.len() {
            if !code[i].is_ascii_alphanumeric() && code[i] != b'-' {
                return None;
            }
            out[i] = code[i];
            i += 1;
        }
        Some(Self(out))
    }

    pub fn code(&self) -> &str {
        let end = self.0.iter().position(|b| *b == 0).unwrap_or(LENGTH);
        std::str::from_utf8(&self.0[..end]).unwrap_or("system")
    }
}

impl std::fmt::Debug for Interface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl From<String> for Interface {
    fn from(code: String) -> Self {
        Self::new(&code)
    }
}

impl From<Interface> for String {
    fn from(value: Interface) -> Self {
        value.code().to_owned()
    }
}

impl super::Preferences {
    /// Versions up to 1.0.2 know only the two flags, so they win and stay in step.
    pub fn interface(&self) -> Interface {
        if self.turkish {
            Interface::TURKISH
        } else if self.custom_ui {
            Interface::CUSTOM
        } else {
            self.interface.unwrap_or(Interface::ENGLISH)
        }
    }

    pub fn set_interface(&mut self, language: Interface) {
        self.turkish = language == Interface::TURKISH;
        self.custom_ui = language == Interface::CUSTOM;
        self.interface = Some(language);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Preferences;
    use super::Interface;

    #[test]
    fn older_settings_keep_their_language() {
        let read = |json: &str| {
            serde_json::from_str::<Preferences>(json)
                .unwrap()
                .interface()
        };
        assert_eq!(Preferences::default().interface(), Interface::SYSTEM);
        assert_eq!(read("{}"), Interface::ENGLISH);
        assert_eq!(read(r#"{"turkish":true}"#), Interface::TURKISH);
        assert_eq!(read(r#"{"custom_ui":true}"#), Interface::CUSTOM);
        assert_eq!(read(r#"{"interface":"de"}"#).code(), "de");
        // A newer version may know more languages. The other settings stay readable.
        assert_eq!(read(r#"{"interface":"tlh"}"#).code(), "tlh");
        for odd in ["", "a/b", "much-too-long-code", "ä"] {
            let json = serde_json::json!({ "interface": odd }).to_string();
            assert_eq!(read(&json), Interface::SYSTEM, "{odd}");
        }
    }

    #[test]
    fn a_choice_survives_saving_and_keeps_the_old_flags_in_step() {
        let mut prefs = Preferences::default();
        for (code, turkish, custom) in [
            ("tr", true, false),
            ("zh-Hans", false, false),
            ("custom", false, true),
            ("system", false, false),
            ("en", false, false),
        ] {
            prefs.set_interface(Interface::new(code));
            assert_eq!((prefs.turkish, prefs.custom_ui), (turkish, custom));
            let saved = serde_json::to_string(&prefs).unwrap();
            let back: Preferences = serde_json::from_str(&saved).unwrap();
            assert_eq!(back.interface().code(), code);
            assert_eq!(back, prefs);
        }
    }
}
