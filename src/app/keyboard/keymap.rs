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
}
