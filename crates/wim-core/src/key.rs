//! Key event types for representing keyboard input.
//!
//! [`KeyCode`] enumerates all supported key types, [`Modifiers`] tracks
//! modifier key state, and [`KeyEvent`] represents a single key press/release.

/// A logical key identifier, independent of modifier state.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// A printable character.
    Char(char),
    /// Enter / Return key.
    Enter,
    /// Escape key.
    Escape,
    /// Backspace key.
    BackSpace,
    /// Tab key.
    Tab,
    /// Space bar.
    Space,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Page Up key.
    PageUp,
    /// Page Down key.
    PageDown,
    /// Home key.
    Home,
    /// End key.
    End,
    /// Delete key.
    Delete,
    /// Left or right Shift key (as a key press).
    Shift,
    /// Left or right Control key.
    Control,
    /// Left or right Alt key.
    Alt,
    /// Super / Windows / Command key.
    Super,
    /// Function key F1–F24.
    F(u8),
    /// Numeric keypad digit 0–9.
    Number(u8),
    /// An unrecognised key code.
    Unknown(u32),
}

/// Modifier key state associated with a key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Shift is held.
    pub shift: bool,
    /// Control is held.
    pub ctrl: bool,
    /// Alt is held.
    pub alt: bool,
    /// Super / Windows / Command is held.
    pub super_: bool,
}

/// A single keyboard event (press or release).
#[derive(Debug, Clone)]
pub struct KeyEvent {
    /// The logical key code.
    pub code: KeyCode,
    /// The character produced by this key, if printable.
    pub text: Option<char>,
    /// Modifier key state at the time of the event.
    pub modifiers: Modifiers,
    /// Whether this is a key release (as opposed to press).
    pub is_release: bool,
}

impl KeyEvent {
    /// Convenience constructor for a printable character key press.
    pub fn from_char(c: char) -> Self {
        Self {
            code: KeyCode::Char(c),
            text: Some(c),
            modifiers: Modifiers::default(),
            is_release: false,
        }
    }

    /// Returns `true` if this key event represents a printable character
    /// (has text and neither Ctrl nor Alt are held).
    pub fn is_printable(&self) -> bool {
        self.text.is_some() && !self.modifiers.ctrl && !self.modifiers.alt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_code_equality() {
        assert_eq!(KeyCode::Enter, KeyCode::Enter);
        assert_eq!(KeyCode::F(1), KeyCode::F(1));
        assert_ne!(KeyCode::F(1), KeyCode::F(2));
        assert_eq!(KeyCode::Char('a'), KeyCode::Char('a'));
        assert_ne!(KeyCode::Char('a'), KeyCode::Char('b'));
        assert_eq!(KeyCode::Unknown(42), KeyCode::Unknown(42));
        assert_ne!(KeyCode::Unknown(1), KeyCode::Unknown(2));
        assert_eq!(KeyCode::Number(5), KeyCode::Number(5));
    }

    #[test]
    fn test_key_event_from_char() {
        let event = KeyEvent::from_char('a');
        assert_eq!(event.code, KeyCode::Char('a'));
        assert_eq!(event.text, Some('a'));
        assert_eq!(event.modifiers, Modifiers::default());
        assert!(!event.is_release);
    }

    #[test]
    fn test_key_event_from_char_uppercase() {
        let event = KeyEvent::from_char('Z');
        assert_eq!(event.code, KeyCode::Char('Z'));
        assert_eq!(event.text, Some('Z'));
    }

    #[test]
    fn test_is_printable_normal() {
        let event = KeyEvent::from_char('a');
        assert!(event.is_printable());
    }

    #[test]
    fn test_is_printable_ctrl() {
        let event = KeyEvent {
            code: KeyCode::Char('a'),
            text: Some('a'),
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
            is_release: false,
        };
        assert!(!event.is_printable());
    }

    #[test]
    fn test_is_printable_alt() {
        let event = KeyEvent {
            code: KeyCode::Char('a'),
            text: Some('a'),
            modifiers: Modifiers {
                alt: true,
                ..Default::default()
            },
            is_release: false,
        };
        assert!(!event.is_printable());
    }

    #[test]
    fn test_is_printable_no_text() {
        let event = KeyEvent {
            code: KeyCode::Enter,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        };
        assert!(!event.is_printable());
    }

    #[test]
    fn test_is_printable_shift_allowed() {
        let event = KeyEvent {
            code: KeyCode::Char('A'),
            text: Some('A'),
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
            is_release: false,
        };
        assert!(event.is_printable());
    }

    #[test]
    fn test_modifiers_default() {
        let m = Modifiers::default();
        assert!(!m.shift);
        assert!(!m.ctrl);
        assert!(!m.alt);
        assert!(!m.super_);
    }

    #[test]
    fn test_modifiers_copy() {
        let m1 = Modifiers {
            shift: true,
            ctrl: false,
            alt: true,
            super_: false,
        };
        let m2 = m1;
        assert!(m2.shift);
        assert!(m2.alt);
        assert!(!m2.ctrl);
    }

    #[test]
    fn test_is_release_field() {
        let event = KeyEvent {
            code: KeyCode::Escape,
            text: None,
            modifiers: Modifiers::default(),
            is_release: true,
        };
        assert!(event.is_release);
    }
}
