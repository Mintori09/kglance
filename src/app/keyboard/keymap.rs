use iced::keyboard::Key;
use iced::keyboard::key::Named;

/// Normalized modifier flags for strict key chord matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ModifierSet {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl ModifierSet {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        alt: false,
        shift: false,
    };
    pub const ALT: Self = Self {
        ctrl: false,
        alt: true,
        shift: false,
    };
    pub const SHIFT: Self = Self {
        ctrl: false,
        alt: false,
        shift: true,
    };
    pub const CTRL_SHIFT: Self = Self {
        ctrl: true,
        alt: false,
        shift: true,
    };

    /// Builds a normalized `ModifierSet` from Iced `Modifiers`.
    /// Maps `command()` to `ctrl` for cross-platform consistency.
    pub fn from_iced(modifiers: iced::keyboard::Modifiers) -> Self {
        Self {
            ctrl: modifiers.control() || modifiers.command(),
            alt: modifiers.alt(),
            shift: modifiers.shift(),
        }
    }
}

/// Normalized key representation.
/// Character keys are stored in lowercase so `Shift+j` and `J` normalize identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyPattern {
    Char(char),
    Named(Named),
}

impl KeyPattern {
    /// Normalizes an Iced `Key` into a `KeyPattern`.
    /// `Key::Character(" ")` is normalized to `KeyPattern::Named(Named::Space)`.
    pub fn from_iced(key: &Key) -> Option<Self> {
        match key {
            Key::Named(named) => Some(Self::Named(*named)),
            Key::Character(s) => {
                if s == " " {
                    Some(Self::Named(Named::Space))
                } else {
                    s.chars().next().map(|c| Self::Char(c.to_ascii_lowercase()))
                }
            }
            Key::Unidentified => None,
        }
    }
}

/// A strict key + modifier combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: KeyPattern,
    pub modifiers: ModifierSet,
}

impl KeyChord {
    pub const fn new(key: KeyPattern, modifiers: ModifierSet) -> Self {
        Self { key, modifiers }
    }

    pub const fn plain(key: KeyPattern) -> Self {
        Self::new(key, ModifierSet::NONE)
    }

    pub const fn ctrl(key: KeyPattern) -> Self {
        Self::new(key, ModifierSet::CTRL)
    }

    pub const fn shift(key: KeyPattern) -> Self {
        Self::new(key, ModifierSet::SHIFT)
    }

    pub const fn alt(key: KeyPattern) -> Self {
        Self::new(key, ModifierSet::ALT)
    }

    pub const fn ctrl_shift(key: KeyPattern) -> Self {
        Self::new(key, ModifierSet::CTRL_SHIFT)
    }

    /// Creates a `KeyChord` from an Iced `Key` and `Modifiers`.
    /// Preserves `shift` if `Key::Character` is an ASCII uppercase letter.
    pub fn from_iced(key: &Key, modifiers: iced::keyboard::Modifiers) -> Option<Self> {
        let pattern = KeyPattern::from_iced(key)?;
        let mut mods = ModifierSet::from_iced(modifiers);
        if let Key::Character(s) = key
            && s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        {
            mods.shift = true;
        }
        Some(Self {
            key: pattern,
            modifiers: mods,
        })
    }
}

/// Tracks held keys and temporary hold-to-activate states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HoldState {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub space: bool,
}

impl HoldState {
    /// Updates hold state on `KeyPressed`.
    pub fn on_key_pressed(&mut self, key: &Key, modifiers: iced::keyboard::Modifiers) {
        self.ctrl =
            modifiers.control() || modifiers.command() || matches!(key, Key::Named(Named::Control));
        self.shift = modifiers.shift() || matches!(key, Key::Named(Named::Shift));
        self.alt = modifiers.alt() || matches!(key, Key::Named(Named::Alt));
        if matches!(
            KeyPattern::from_iced(key),
            Some(KeyPattern::Named(Named::Space))
        ) {
            self.space = true;
        }
    }

    /// Updates hold state on `KeyReleased`.
    pub fn on_key_released(&mut self, key: &Key, modifiers: iced::keyboard::Modifiers) {
        self.ctrl = modifiers.control() || modifiers.command();
        self.shift = modifiers.shift();
        self.alt = modifiers.alt();
        if matches!(key, Key::Named(Named::Control)) {
            self.ctrl = false;
        }
        if matches!(key, Key::Named(Named::Shift)) {
            self.shift = false;
        }
        if matches!(key, Key::Named(Named::Alt)) {
            self.alt = false;
        }
        if matches!(
            KeyPattern::from_iced(key),
            Some(KeyPattern::Named(Named::Space))
        ) {
            self.space = false;
        }
    }

    /// Syncs modifier hold flags from `ModifiersChanged`.
    pub fn on_modifiers_changed(&mut self, modifiers: iced::keyboard::Modifiers) {
        self.ctrl = modifiers.control() || modifiers.command();
        self.shift = modifiers.shift();
        self.alt = modifiers.alt();
    }
}

/// Error returned when parsing a key chord string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyParseError {
    Empty,
    MissingKey,
    UnknownToken(String),
}

impl std::fmt::Display for KeyParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "empty key chord"),
            Self::MissingKey => write!(f, "missing key in chord"),
            Self::UnknownToken(token) => write!(f, "unknown key or modifier: {token}"),
        }
    }
}

impl std::error::Error for KeyParseError {}

impl KeyChord {
    /// Parses a human-readable key chord such as `"ctrl+f"`, `"ctrl+F"`,
    /// `"ctrl+shift+f"`, `"ctrl+alt+left"`, `"ctrl++"`.
    pub fn parse(input: &str) -> Result<Self, KeyParseError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(KeyParseError::Empty);
        }

        // Handle literal `+` key (e.g. `"+"` or `"ctrl++"`).
        let (mod_part, explicit_plus) = if trimmed == "+" {
            ("", true)
        } else if let Some(prefix) = trimmed.strip_suffix("++") {
            (prefix, true)
        } else {
            (trimmed, false)
        };

        let mut modifiers = ModifierSet::NONE;
        let mut key: Option<KeyPattern> = if explicit_plus {
            Some(KeyPattern::Char('+'))
        } else {
            None
        };

        for raw_token in mod_part.split('+').map(str::trim).filter(|s| !s.is_empty()) {
            let lower = raw_token.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" | "cmd" | "super" => modifiers.ctrl = true,
                "alt" | "option" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                _ if key.is_none() => {
                    key = Some(parse_key_token(raw_token, &lower, &mut modifiers)?);
                }
                _ => return Err(KeyParseError::UnknownToken(raw_token.to_string())),
            }
        }

        let key = key.ok_or(KeyParseError::MissingKey)?;
        Ok(Self { key, modifiers })
    }
}

impl std::str::FromStr for KeyChord {
    type Err = KeyParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

fn parse_key_token(
    raw: &str,
    lower: &str,
    modifiers: &mut ModifierSet,
) -> Result<KeyPattern, KeyParseError> {
    let named = match lower {
        "enter" | "return" => Some(Named::Enter),
        "esc" | "escape" => Some(Named::Escape),
        "space" => Some(Named::Space),
        "tab" => Some(Named::Tab),
        "backspace" => Some(Named::Backspace),
        "delete" | "del" => Some(Named::Delete),
        "home" => Some(Named::Home),
        "end" => Some(Named::End),
        "pageup" | "page_up" | "pgup" => Some(Named::PageUp),
        "pagedown" | "page_down" | "pgdn" => Some(Named::PageDown),
        "up" | "arrowup" | "arrow_up" => Some(Named::ArrowUp),
        "down" | "arrowdown" | "arrow_down" => Some(Named::ArrowDown),
        "left" | "arrowleft" | "arrow_left" => Some(Named::ArrowLeft),
        "right" | "arrowright" | "arrow_right" => Some(Named::ArrowRight),
        "f1" => Some(Named::F1),
        "f2" => Some(Named::F2),
        "f3" => Some(Named::F3),
        "f4" => Some(Named::F4),
        "f5" => Some(Named::F5),
        "f6" => Some(Named::F6),
        "f7" => Some(Named::F7),
        "f8" => Some(Named::F8),
        "f9" => Some(Named::F9),
        "f10" => Some(Named::F10),
        "f11" => Some(Named::F11),
        "f12" => Some(Named::F12),
        _ => None,
    };

    if let Some(n) = named {
        return Ok(KeyPattern::Named(n));
    }

    let mut chars = raw.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if ch.is_ascii_uppercase() {
            modifiers.shift = true;
        }
        return Ok(KeyPattern::Char(ch.to_ascii_lowercase()));
    }

    Err(KeyParseError::UnknownToken(raw.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::Modifiers;

    #[test]
    fn key_chord_normalizes_uppercase_and_space() {
        let upper = KeyChord::from_iced(&Key::Character("J".into()), Modifiers::empty());
        let shift_lower = KeyChord::from_iced(&Key::Character("j".into()), Modifiers::SHIFT);
        assert_eq!(upper, shift_lower);
        assert_eq!(upper, Some(KeyChord::shift(KeyPattern::Char('j'))));

        let space_char = KeyChord::from_iced(&Key::Character(" ".into()), Modifiers::empty());
        let space_named = KeyChord::from_iced(&Key::Named(Named::Space), Modifiers::empty());
        assert_eq!(space_char, space_named);
    }

    #[test]
    fn strict_modifier_matching_distinguishes_ctrl_and_ctrl_shift() {
        let ctrl_c = KeyChord::from_iced(&Key::Character("c".into()), Modifiers::CTRL);
        let ctrl_shift_c = KeyChord::from_iced(
            &Key::Character("c".into()),
            Modifiers::CTRL | Modifiers::SHIFT,
        );
        assert_ne!(ctrl_c, ctrl_shift_c);
    }

    #[test]
    fn hold_state_tracks_press_and_release() {
        let mut hold = HoldState::default();
        hold.on_key_pressed(&Key::Named(Named::Space), Modifiers::ALT);
        assert!(hold.space);
        assert!(hold.alt);

        hold.on_key_released(&Key::Named(Named::Space), Modifiers::empty());
        assert!(!hold.space);
        assert!(!hold.alt);
    }

    #[test]
    fn parse_key_chords_normalizes_modifiers_and_case() {
        assert_eq!(
            KeyChord::parse("ctrl+f"),
            Ok(KeyChord::ctrl(KeyPattern::Char('f')))
        );
        assert_eq!(
            KeyChord::parse("ctrl+F"),
            Ok(KeyChord::ctrl_shift(KeyPattern::Char('f')))
        );
        assert_eq!(
            KeyChord::parse("ctrl+shift+f"),
            Ok(KeyChord::ctrl_shift(KeyPattern::Char('f')))
        );
        assert_eq!(
            KeyChord::parse("ctrl+alt+left"),
            Ok(KeyChord::new(
                KeyPattern::Named(Named::ArrowLeft),
                ModifierSet {
                    ctrl: true,
                    alt: true,
                    shift: false,
                }
            ))
        );
        assert_eq!(
            KeyChord::parse("ctrl++"),
            Ok(KeyChord::ctrl(KeyPattern::Char('+')))
        );
        assert_eq!(
            KeyChord::parse("space"),
            Ok(KeyChord::plain(KeyPattern::Named(Named::Space)))
        );
        assert!(KeyChord::parse("").is_err());
        assert!(KeyChord::parse("ctrl+").is_err());
    }

    #[test]
    fn parse_ctrl_shift_and_ctrl_alt_combinations() {
        // Order-independent ctrl+shift and uppercase equivalence
        assert_eq!(
            KeyChord::parse("shift+ctrl+z"),
            KeyChord::parse("ctrl+shift+z")
        );
        assert_eq!(KeyChord::parse("ctrl+Z"), KeyChord::parse("ctrl+shift+z"));
        assert_eq!(
            KeyChord::parse("ctrl+shift+tab"),
            Ok(KeyChord::ctrl_shift(KeyPattern::Named(Named::Tab)))
        );

        // ctrl+alt combinations
        assert_eq!(
            KeyChord::parse("alt+ctrl+delete"),
            KeyChord::parse("ctrl+alt+del")
        );
        assert_eq!(
            KeyChord::parse("ctrl+alt+page_down"),
            Ok(KeyChord::new(
                KeyPattern::Named(Named::PageDown),
                ModifierSet {
                    ctrl: true,
                    alt: true,
                    shift: false,
                }
            ))
        );

        // Consistency between KeyChord::from_iced and KeyChord::parse
        let iced_ctrl_shift = KeyChord::from_iced(
            &Key::Character("r".into()),
            Modifiers::CTRL | Modifiers::SHIFT,
        );
        assert_eq!(iced_ctrl_shift, KeyChord::parse("ctrl+shift+r").ok());

        let iced_ctrl_alt = KeyChord::from_iced(
            &Key::Named(Named::ArrowRight),
            Modifiers::CTRL | Modifiers::ALT,
        );
        assert_eq!(iced_ctrl_alt, KeyChord::parse("ctrl+alt+right").ok());
    }

    #[test]
    fn parse_rejects_invalid_and_modifier_only_chords() {
        assert_eq!(KeyChord::parse(""), Err(KeyParseError::Empty));
        assert_eq!(KeyChord::parse("   "), Err(KeyParseError::Empty));

        assert_eq!(KeyChord::parse("ctrl"), Err(KeyParseError::MissingKey));
        assert_eq!(
            KeyChord::parse("ctrl+shift"),
            Err(KeyParseError::MissingKey)
        );
        assert_eq!(KeyChord::parse("shift+alt"), Err(KeyParseError::MissingKey));
        assert_eq!(KeyChord::parse("ctrl+"), Err(KeyParseError::MissingKey));

        assert_eq!(
            KeyChord::parse("ctrl+unknown_key"),
            Err(KeyParseError::UnknownToken("unknown_key".to_string()))
        );
        assert_eq!(
            KeyChord::parse("ctrl+f+g"),
            Err(KeyParseError::UnknownToken("g".to_string()))
        );
    }
}
