//! [`EchoComposer`] processor for the built-in echo schema.
//!
//! Immediately commits any printable ASCII character and passes
//! non-printable keys through to the engine.

use super::Component;
use crate::component::processor::{ProcessResult, Processor};
use crate::context::Context;
use crate::key::KeyEvent;
use crate::session::Session;

/// A processor that immediately commits printable ASCII characters.
///
/// Used by the built-in `builtin_echo` schema to provide direct
/// ASCII passthrough without IME composition.
#[derive(Debug)]
pub struct EchoComposer;

impl EchoComposer {
    /// Create a new `EchoComposer`.
    pub fn new() -> Self {
        Self
    }
}

impl Default for EchoComposer {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for EchoComposer {
    fn name(&self) -> &'static str {
        "echo"
    }
}

impl Processor for EchoComposer {
    fn process(&self, _ctx: &Context, key: &KeyEvent, _session: &mut Session) -> ProcessResult {
        if let Some(ch) = key.text {
            if ch.is_ascii() {
                return ProcessResult::Commit(ch.to_string());
            }
        }
        ProcessResult::PassThrough
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{KeyCode, KeyEvent, Modifiers};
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
    fn test_echo_commits_printable_ascii() {
        let echo = EchoComposer::new();
        let mut session = Session::new();
        let result = echo.process(&dummy_ctx(), &KeyEvent::from_char('a'), &mut session);
        assert_eq!(result, ProcessResult::Commit("a".to_string()));
    }

    #[test]
    fn test_echo_commits_uppercase() {
        let echo = EchoComposer::new();
        let mut session = Session::new();
        let result = echo.process(&dummy_ctx(), &KeyEvent::from_char('Z'), &mut session);
        assert_eq!(result, ProcessResult::Commit("Z".to_string()));
    }

    #[test]
    fn test_echo_passthrough_non_printable() {
        let echo = EchoComposer::new();
        let mut session = Session::new();
        let result = echo.process(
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
    fn test_echo_passthrough_escape() {
        let echo = EchoComposer::new();
        let mut session = Session::new();
        let result = echo.process(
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
    fn test_echo_component_name() {
        let echo = EchoComposer::new();
        assert_eq!(echo.name(), "echo");
    }
}
