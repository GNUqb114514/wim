//! [`AsciiComposer`] processor for toggling Chinese/English input mode.
//!
//! Pressing F1 toggles ASCII mode. In ASCII mode, all printable ASCII
//! characters are immediately committed. In normal mode, keys are passed
//! through to subsequent processors.
//!
//! Thread-safe via [`AtomicBool`].

use std::sync::atomic::{AtomicBool, Ordering};

use super::Component;
use crate::component::processor::{ProcessResult, Processor};
use crate::context::Context;
use crate::key::KeyEvent;
use crate::session::Session;

/// A processor that toggles Chinese/English input mode.
///
/// Pressing F1 toggles between Chinese (IME) mode and ASCII passthrough mode.
/// In ASCII mode, all printable ASCII characters are immediately committed.
///
/// Thread-safe via [`AtomicBool`].
#[derive(Debug)]
pub struct AsciiComposer {
    /// Whether ASCII passthrough mode is active.
    ascii_mode: AtomicBool,
}

impl AsciiComposer {
    /// Create a new `AsciiComposer` in Chinese mode (off).
    pub fn new() -> Self {
        Self {
            ascii_mode: AtomicBool::new(false),
        }
    }

    /// Check whether ASCII mode is currently active.
    pub fn is_ascii_mode(&self) -> bool {
        self.ascii_mode.load(Ordering::Relaxed)
    }

    /// Set ASCII mode on or off.
    pub fn set_ascii_mode(&self, mode: bool) {
        self.ascii_mode.store(mode, Ordering::Relaxed);
    }

    /// Toggle ASCII mode.
    pub fn toggle(&self) {
        let current = self.ascii_mode.load(Ordering::Relaxed);
        self.ascii_mode.store(!current, Ordering::Relaxed);
    }
}

impl Default for AsciiComposer {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for AsciiComposer {
    fn name(&self) -> &'static str {
        "ascii_composer"
    }
}

impl Processor for AsciiComposer {
    fn process(&self, _ctx: &Context, key: &KeyEvent, _session: &mut Session) -> ProcessResult {
        if matches!(key.code, crate::key::KeyCode::F(1)) {
            self.toggle();
            return ProcessResult::Accepted;
        }

        if self.ascii_mode.load(Ordering::Relaxed) {
            if let Some(ch) = key.text {
                if ch.is_ascii() {
                    return ProcessResult::Commit(ch.to_string());
                }
            }
            ProcessResult::Accepted
        } else {
            ProcessResult::PassThrough
        }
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
    fn test_ascii_composer_initial_mode_off() {
        let composer = AsciiComposer::new();
        assert!(!composer.is_ascii_mode());
    }

    #[test]
    fn test_ascii_composer_default() {
        let composer = AsciiComposer::default();
        assert!(!composer.is_ascii_mode());
    }

    #[test]
    fn test_ascii_composer_f1_toggle() {
        let composer = AsciiComposer::new();
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(
            &ctx,
            &KeyEvent {
                code: KeyCode::F(1),
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
        assert!(composer.is_ascii_mode());

        let result = composer.process(
            &ctx,
            &KeyEvent {
                code: KeyCode::F(1),
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
        assert!(!composer.is_ascii_mode());
    }

    #[test]
    fn test_ascii_composer_set_mode() {
        let composer = AsciiComposer::new();
        composer.set_ascii_mode(true);
        assert!(composer.is_ascii_mode());
        composer.set_ascii_mode(false);
        assert!(!composer.is_ascii_mode());
    }

    #[test]
    fn test_ascii_composer_toggle() {
        let composer = AsciiComposer::new();
        composer.toggle();
        assert!(composer.is_ascii_mode());
        composer.toggle();
        assert!(!composer.is_ascii_mode());
    }

    #[test]
    fn test_ascii_composer_ascii_mode_commits_printable() {
        let composer = AsciiComposer::new();
        composer.set_ascii_mode(true);
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(&ctx, &KeyEvent::from_char('a'), &mut session);
        assert_eq!(result, ProcessResult::Commit("a".to_string()));
    }

    #[test]
    fn test_ascii_composer_ascii_mode_commits_uppercase() {
        let composer = AsciiComposer::new();
        composer.set_ascii_mode(true);
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(&ctx, &KeyEvent::from_char('Z'), &mut session);
        assert_eq!(result, ProcessResult::Commit("Z".to_string()));
    }

    #[test]
    fn test_ascii_composer_ascii_mode_accepts_non_ascii() {
        let composer = AsciiComposer::new();
        composer.set_ascii_mode(true);
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(
            &ctx,
            &KeyEvent {
                code: KeyCode::Enter,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
    }

    #[test]
    fn test_ascii_composer_ascii_mode_accepts_non_printable() {
        let composer = AsciiComposer::new();
        composer.set_ascii_mode(true);
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(
            &ctx,
            &KeyEvent {
                code: KeyCode::Escape,
                text: None,
                modifiers: Modifiers::default(),
                is_release: false,
            },
            &mut session,
        );
        assert_eq!(result, ProcessResult::Accepted);
    }

    #[test]
    fn test_ascii_composer_normal_mode_passthrough() {
        let composer = AsciiComposer::new();
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(&ctx, &KeyEvent::from_char('a'), &mut session);
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_ascii_composer_normal_mode_passthrough_enter() {
        let composer = AsciiComposer::new();
        let ctx = dummy_ctx();
        let mut session = Session::new();

        let result = composer.process(
            &ctx,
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
    fn test_ascii_composer_component_name() {
        let composer = AsciiComposer::new();
        assert_eq!(composer.name(), "ascii_composer");
    }
}
