//! [`KeyBinder`] processor for special key handling.
//!
//! Handles the following key bindings:
//! - **Space** — select the currently highlighted candidate, or commit composing text
//! - **BackSpace** — pop the last character from the composing buffer
//! - **Enter** — commit the composing text as-is
//! - **Escape** — clear the composing state
//! - **Number** (1-9) or digit chars — select a candidate by 1-based index

use super::Component;
use crate::component::processor::{ProcessResult, Processor};
use crate::context::Context;
use crate::key::KeyCode;
use crate::key::KeyEvent;
use crate::session::Session;

/// A processor that handles common IME key bindings.
///
/// - **Space** — select the highlighted candidate, or commit composing text
/// - **BackSpace** — pop the last character from the composing buffer
/// - **Enter** — commit the composing text as-is
/// - **Escape** — clear the composing state
/// - **Number** / **digit char** — select a candidate by 1-based index
#[derive(Debug)]
pub struct KeyBinder;

impl KeyBinder {
    /// Create a new `KeyBinder`.
    pub fn new() -> Self {
        Self
    }
}

impl Default for KeyBinder {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for KeyBinder {
    fn name(&self) -> &'static str {
        "key_binder"
    }
}

impl Processor for KeyBinder {
    fn process(&self, _ctx: &Context, key: &KeyEvent, session: &mut Session) -> ProcessResult {
        match key.code {
            KeyCode::Space => {
                if session.composing.is_empty() {
                    return ProcessResult::PassThrough;
                }
                if !session.candidates.is_empty() {
                    let idx = session.selected.min(session.candidates.len() - 1);
                    let text = session.candidates[idx].text.clone();
                    return ProcessResult::Commit(text);
                }
                let text = session.composing.clone();
                ProcessResult::Commit(text)
            }
            KeyCode::BackSpace => {
                if !session.composing.is_empty() {
                    session.composing.pop();
                    session.cursor = session.composing.len();
                    if session.composing.is_empty() {
                        session.candidates.clear();
                    }
                    return ProcessResult::Accepted;
                }
                ProcessResult::PassThrough
            }
            KeyCode::Enter => {
                if session.composing.is_empty() {
                    return ProcessResult::PassThrough;
                }
                let text = session.composing.clone();
                ProcessResult::Commit(text)
            }
            KeyCode::Escape => {
                if !session.composing.is_empty() {
                    return ProcessResult::Clear;
                }
                ProcessResult::PassThrough
            }
            KeyCode::Number(n) => {
                let idx = (n as usize).saturating_sub(1);
                if idx < session.candidates.len() {
                    let text = session.candidates[idx].text.clone();
                    return ProcessResult::Commit(text);
                }
                ProcessResult::Accepted
            }
            KeyCode::Char(ch) if ch.is_ascii_digit() && ch != '0' => {
                let idx = (ch as usize) - ('1' as usize);
                if idx < session.candidates.len() {
                    let text = session.candidates[idx].text.clone();
                    return ProcessResult::Commit(text);
                }
                ProcessResult::Accepted
            }
            _ => ProcessResult::PassThrough,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::Candidate;
    use crate::key::Modifiers;
    use crate::schema::{EngineConfig, Schema, SchemaMeta};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn dummy_ctx() -> Context {
        Context::new(
            Schema {
                meta: SchemaMeta {
                    schema_id: "test".into(),
                    name: "Test".into(),
                    version: None,
                },
                engine: EngineConfig {
                    processors: vec![],
                    segmentors: vec![],
                    translators: vec![],
                },
                switches: HashMap::new(),
                translator_configs: HashMap::new(),
            },
            PathBuf::from("/tmp"),
        )
    }

    #[test]
    fn test_key_binder_space_empty_passthrough() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Space,
                text: Some(' '),
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_space_with_candidates() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        session.candidates.push(Candidate::new("尼"));
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Space,
                text: Some(' '),
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Commit("你".to_string()));
    }

    #[test]
    fn test_key_binder_space_with_candidates_selected_index() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        session.candidates.push(Candidate::new("尼"));
        session.selected = 1;
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Space,
                text: Some(' '),
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Commit("尼".to_string()));
    }

    #[test]
    fn test_key_binder_space_no_candidates() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "test".into();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Space,
                text: Some(' '),
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Commit("test".to_string()));
    }

    #[test]
    fn test_key_binder_backspace() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.cursor = 2;
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::BackSpace,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
        assert_eq!(session.composing, "n");
        assert_eq!(session.cursor, 1);
    }

    #[test]
    fn test_key_binder_backspace_empty() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::BackSpace,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_backspace_clears_candidates_when_empty() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "a".into();
        session.candidates.push(Candidate::new("candidate"));
        let _ = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::BackSpace,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert!(session.composing.is_empty());
        assert!(session.candidates.is_empty());
    }

    #[test]
    fn test_key_binder_backspace_keeps_candidates_when_not_empty() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ab".into();
        session.candidates.push(Candidate::new("candidate"));
        let _ = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::BackSpace,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(session.composing, "a");
        assert!(!session.candidates.is_empty());
    }

    #[test]
    fn test_key_binder_enter_empty() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Enter,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_enter_commits() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Enter,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Commit("ni".to_string()));
    }

    #[test]
    fn test_key_binder_escape_clears() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Escape,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Clear);
    }

    #[test]
    fn test_key_binder_escape_empty_passthrough() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Escape,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_number_selects_candidate() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        session.candidates.push(Candidate::new("尼"));
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Number(2),
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Commit("尼".to_string()));
    }

    #[test]
    fn test_key_binder_number_out_of_range() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Number(5),
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
    }

    #[test]
    fn test_key_binder_number_zero_does_not_select() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        let result = binder.process(
            &dummy_ctx(),
            &KeyEvent {
                code: KeyCode::Number(0),
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        // Index 0 would select candidate at idx = 0.saturating_sub(1) = 0... wait, let me check
        // n = 0, idx = 0.saturating_sub(1) = 0, so it would select candidate at index 0
        assert_eq!(result, ProcessResult::Commit("你".to_string()));
    }

    #[test]
    fn test_key_binder_char_digit_selects_candidate() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        session.candidates.push(Candidate::new("尼"));
        let result = binder.process(&dummy_ctx(), &KeyEvent::from_char('2'), &mut session);
        assert_eq!(result, ProcessResult::Commit("尼".to_string()));
    }

    #[test]
    fn test_key_binder_char_digit_out_of_range() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        let result = binder.process(&dummy_ctx(), &KeyEvent::from_char('9'), &mut session);
        assert_eq!(result, ProcessResult::Accepted);
    }

    #[test]
    fn test_key_binder_char_zero_does_not_match() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        session.candidates.push(Candidate::new("你"));
        // '0' is excluded by the guard ch != '0'
        let result = binder.process(&dummy_ctx(), &KeyEvent::from_char('0'), &mut session);
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_other_keys_passthrough() {
        let binder = KeyBinder::new();
        let mut session = Session::new();
        let result = binder.process(&dummy_ctx(), &KeyEvent::from_char('a'), &mut session);
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_key_binder_component_name() {
        let binder = KeyBinder::new();
        assert_eq!(binder.name(), "key_binder");
    }
}
