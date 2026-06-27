//! Main [`Engine`] that orchestrates the IME processing pipeline.
//!
//! The engine owns a [`ConfigLoader`], a
//! [`Session`], and a [`Pipeline`].
//! It responds to [`KeyEvent`]s by running the processor chain,
//! updating composing state, running segmentors and translators, and returning
//! an [`EngineOutput`] describing the result.

use std::path::Path;

use crate::Result;
use crate::candidate::sort_candidates;
use crate::component::ascii_composer::AsciiComposer;
use crate::component::echo_composer::EchoComposer;
use crate::component::key_binder::KeyBinder;
use crate::component::pinyin_segmentor::PinyinSegmentor;
use crate::component::pinyin_translator::PinyinTranslator;
use crate::component::processor::{ProcessResult, Processor};
use crate::component::segmentor::Segmentor;
use crate::component::translator::Translator;
use crate::config::{ConfigLoader, WimConfig};
use crate::context::Context;
use crate::key::{KeyCode, KeyEvent};
use crate::pipeline::Pipeline;
use crate::schema::{BUILTIN_ECHO_ID, Schema};
use crate::session::{Session, SessionStatus};

/// The result of processing a single [`KeyEvent`] through the engine.
pub enum EngineOutput {
    /// The engine is still composing — the frontend should display the composing
    /// buffer and candidate list from the provided [`SessionStatus`].
    Composing(SessionStatus),
    /// A chunk of text has been committed and should be forwarded to the
    /// application.
    Committed { text: String },
    /// The key was not handled by any processor and the engine has no
    /// active composing state. Frontends may forward the key to the system.
    Passthrough,
}

/// Main IME engine that owns configuration, session state, and the pipeline.
///
/// Create an instance with [`Engine::new`], then feed keyboard events with
/// [`Engine::process_key`].
///
/// The engine tracks two schema identities:
/// - [`active_schema_id`](Engine) — the currently active schema (may be
///   `builtin_echo` or a user-configured schema).
/// - [`default_schema_id`](Engine) — the user's configured default schema
///   (never `builtin_echo` unless no user schemas exist).
///
/// Pressing the toggle key ([`KeyCode::F(1)`](crate::key::KeyCode::F) by default)
/// switches between the default and echo schemas, providing a global
/// Chinese/English mode toggle at the engine level rather than inside any
/// individual schema.
pub struct Engine {
    config_loader: ConfigLoader,
    active_schema_id: String,
    default_schema_id: String,
    session: Session,
    pipeline: Pipeline,
    toggle_key: KeyCode,
}

/// Parse the `toggle_key` setting from `default.toml` into a [`KeyCode`].
///
/// Accepts any key name from the keyboard:
/// - Function keys: `F1`–`F24`
/// - Named keys: `Shift`, `Control`/`Ctrl`, `Alt`, `Super`,
///   `Enter`, `Escape`/`Esc`, `BackSpace`/`Backspace`, `Tab`, `Space`,
///   `Left`, `Right`, `Up`, `Down`, `PageUp`/`PageDown`, `Home`, `End`, `Delete`
/// - Numpad: `Number0`–`Number9`
/// - A single printable character: `"a"`, `","`, `"1"`, …
/// - A raw scancode as a decimal number (32–255)
///
/// Defaults to [`KeyCode::F(1)`] when unset or unrecognised.
fn parse_toggle_key(config: &WimConfig) -> KeyCode {
    let s = match config.toggle_key.as_deref() {
        Some(s) => s,
        None => return KeyCode::F(1),
    };

    // Function keys F1..F24
    if let Some(n) = s.strip_prefix('F').or_else(|| s.strip_prefix('f')) {
        if let Ok(n) = n.parse::<u8>() {
            return KeyCode::F(n);
        }
    }

    match s {
        "Shift" | "shift" => return KeyCode::Shift,
        "Control" | "Ctrl" | "control" | "ctrl" => return KeyCode::Control,
        "Alt" | "alt" => return KeyCode::Alt,
        "Super" | "super" => return KeyCode::Super,
        "Enter" | "enter" => return KeyCode::Enter,
        "Escape" | "Esc" | "escape" | "esc" => return KeyCode::Escape,
        "BackSpace" | "Backspace" | "backspace" => return KeyCode::BackSpace,
        "Tab" | "tab" => return KeyCode::Tab,
        "Space" | "space" => return KeyCode::Space,
        "Left" | "left" => return KeyCode::Left,
        "Right" | "right" => return KeyCode::Right,
        "Up" | "up" => return KeyCode::Up,
        "Down" | "down" => return KeyCode::Down,
        "PageUp" | "pageup" => return KeyCode::PageUp,
        "PageDown" | "pagedown" => return KeyCode::PageDown,
        "Home" | "home" => return KeyCode::Home,
        "End" | "end" => return KeyCode::End,
        "Delete" | "delete" => return KeyCode::Delete,
        _ => {}
    }

    // Numpad: "Number0".."Number9"
    if let Some(n) = s.strip_prefix("Number").or_else(|| s.strip_prefix("number")) {
        if let Ok(n) = n.parse::<u8>() {
            if n <= 9 {
                return KeyCode::Number(n);
            }
        }
    }

    // Single printable character
    if let Ok(ch) = s.parse::<char>() {
        if ch.is_ascii_graphic() || ch == ' ' {
            return KeyCode::Char(ch);
        }
    }

    // Raw scancode as decimal number 32–255
    if let Ok(n) = s.parse::<u32>() {
        if (32..=255).contains(&n) {
            return KeyCode::Unknown(n);
        }
    }

    KeyCode::F(1)
}

impl Engine {
    /// Create a new engine from a configuration directory.
    ///
    /// Loads `default.toml` and scans `schemas/*/schema.toml` for available
    /// input schemes.  The built-in echo schema is always available as a
    /// fallback, so the engine is guaranteed to have an active schema.
    ///
    /// The toggle key defaults to F1 and can be overridden via
    /// `toggle_key` in `default.toml`.
    pub fn new(config_dir: &Path) -> Result<Self> {
        let config_loader = ConfigLoader::new(config_dir)?;

        let active_schema = config_loader.active_schema();
        let active_schema_id = active_schema.schema_id().to_string();
        let default_schema_id = config_loader.default_schema_id().to_string();
        let toggle_key = parse_toggle_key(config_loader.config());

        let mut engine = Self {
            config_loader,
            active_schema_id,
            default_schema_id,
            session: Session::new(),
            pipeline: Pipeline::new(),
            toggle_key,
        };
        engine.build_pipeline()?;
        Ok(engine)
    }

    /// Build the pipeline for the active schema by matching component names
    /// against registered implementations.
    fn build_pipeline(&mut self) -> Result<()> {
        let schema = self
            .config_loader
            .get_schema(&self.active_schema_id)
            .ok_or_else(|| crate::Error::UnknownSchema(self.active_schema_id.clone()))?;

        for name in &schema.engine.processors {
            if let Some(processor) = self.create_processor(name) {
                self.pipeline.register_processor(processor);
            }
        }

        for name in &schema.engine.segmentors {
            if let Some(segmentor) = self.create_segmentor(name) {
                self.pipeline.register_segmentor(segmentor);
            }
        }

        for name in &schema.engine.translators {
            if let Some(translator) = self.create_translator(name) {
                self.pipeline.register_translator(translator);
            }
        }

        Ok(())
    }

    /// Look up a processor implementation by name string.
    fn create_processor(&self, name: &str) -> Option<Box<dyn Processor>> {
        match name {
            "ascii_composer" => Some(Box::new(AsciiComposer::new())),
            "echo" => Some(Box::new(EchoComposer::new())),
            "key_binder" => Some(Box::new(KeyBinder::new())),
            _ => {
                log::warn!("Unknown processor: {}", name);
                None
            }
        }
    }

    /// Look up a segmentor implementation by name string.
    fn create_segmentor(&self, name: &str) -> Option<Box<dyn Segmentor>> {
        match name {
            "pinyin_segmentor" => Some(Box::new(PinyinSegmentor::new())),
            _ => {
                log::warn!("Unknown segmentor: {}", name);
                None
            }
        }
    }

    /// Look up a translator implementation by name string.
    ///
    /// The `pinyin_translator` variant reads its `dict` and `initial_quality`
    /// configuration from the schema's `[translator.pinyin_translator]` TOML
    /// section.
    fn create_translator(&self, name: &str) -> Option<Box<dyn Translator>> {
        match name {
            "pinyin_translator" => {
                let schema = self.config_loader.get_schema(&self.active_schema_id)?;
                let schema_dir = self
                    .config_loader
                    .config_dir()
                    .join("schemas")
                    .join(&schema.meta.schema_id);

                // TOML [translator.pinyin_translator] creates nested key "translator" -> {"pinyin_translator": {...}}
                let translator_config = schema
                    .translator_configs
                    .get("translator")
                    .and_then(|v| v.get("pinyin_translator"));

                let dict_path = translator_config
                    .and_then(|v| v.get("dict"))
                    .and_then(|v| v.as_str())
                    .map(|rel| schema_dir.join(rel))
                    .unwrap_or_else(|| schema_dir.join("pinyin.dict.toml"));

                let initial_quality = translator_config
                    .and_then(|v| v.get("initial_quality"))
                    .and_then(|v| v.as_float())
                    .unwrap_or(1.0);

                Some(Box::new(PinyinTranslator::new(&dict_path, initial_quality)))
            }
            _ => {
                log::warn!("Unknown translator: {}", name);
                None
            }
        }
    }

    /// Build a [`Context`] from the active schema for passing to components.
    fn build_context(&self) -> Option<Context> {
        let schema = self.config_loader.get_schema(&self.active_schema_id)?;
        let schema_dir = self
            .config_loader
            .config_dir()
            .join("schemas")
            .join(&schema.meta.schema_id);
        Some(Context::new(schema.clone(), schema_dir))
    }

    /// Run the segmentor and translator chains, then sort and store candidates.
    fn recalc_candidates(&mut self, ctx: &Context) {
        let segments = self.pipeline.segment(ctx, &self.session);
        if !segments.is_empty() {
            let translated = self.pipeline.translate(ctx, &segments);
            let mut candidates: Vec<_> = translated.into_iter().flat_map(|(_, cs)| cs).collect();
            sort_candidates(&mut candidates);
            self.session.candidates = candidates;
        } else {
            self.session.candidates.clear();
        }
    }

    /// Process a single key event through the pipeline.
    ///
    /// Before running the pipeline, the engine checks for the toggle key
    /// (default F1).  If pressed, the engine switches between the
    /// user-configured default schema and the built-in echo schema,
    /// providing a global Chinese/English mode toggle.
    ///
    /// Returns an [`EngineOutput`] describing the result. The caller should
    /// inspect the output and update the UI / commit text accordingly.
    pub fn process_key(&mut self, event: KeyEvent) -> EngineOutput {
        // Engine-level toggle: switch between default and echo schema
        if event.code == self.toggle_key {
            let target = if self.active_schema_id == BUILTIN_ECHO_ID {
                self.default_schema_id.clone()
            } else {
                BUILTIN_ECHO_ID.to_string()
            };
            if target != self.active_schema_id {
                self.activate_schema(&target).ok();
            }
            return EngineOutput::Composing(self.session.status());
        }

        let ctx = self.build_context();

        let result = if let Some(ref ctx) = ctx {
            self.pipeline.process_key(ctx, &event, &mut self.session)
        } else {
            ProcessResult::PassThrough
        };

        match result {
            ProcessResult::Accepted => {
                if !self.session.composing.is_empty() {
                    if let Some(ref ctx) = ctx {
                        self.recalc_candidates(ctx);
                    }
                }
                EngineOutput::Composing(self.session.status())
            }
            ProcessResult::Commit(text) => {
                let entry = self.session.commit(&text);
                self.pipeline.learn(&entry);
                EngineOutput::Committed { text }
            }
            ProcessResult::Clear => {
                self.session.clear();
                EngineOutput::Composing(self.session.status())
            }
            ProcessResult::PassThrough => {
                if let Some(ch) = event.text {
                    if ch.is_ascii_lowercase() || ch.is_ascii_uppercase() {
                        let lower = ch.to_ascii_lowercase();
                        self.session.composing.push(lower);
                        self.session.cursor = self.session.composing.len();

                        if let Some(ref ctx) = ctx {
                            self.recalc_candidates(ctx);
                        }

                        return EngineOutput::Composing(self.session.status());
                    }
                }
                EngineOutput::Passthrough
            }
        }
    }

    /// Switch to a different input scheme by schema ID.
    ///
    /// Clears the current session and rebuilds the pipeline for the new schema.
    /// Returns [`crate::Error::UnknownSchema`] if the schema ID is not loaded.
    pub fn activate_schema(&mut self, schema_id: &str) -> Result<()> {
        if !self.config_loader.schemas().contains_key(schema_id) {
            return Err(crate::Error::UnknownSchema(schema_id.to_string()));
        }
        self.active_schema_id = schema_id.to_string();
        self.session.clear();
        self.pipeline = Pipeline::new();
        self.build_pipeline()?;
        Ok(())
    }

    /// Return a snapshot of the current session status for the frontend.
    pub fn session_status(&self) -> SessionStatus {
        self.session.status()
    }

    /// Select a candidate by index in the current candidate list.
    ///
    /// Does nothing if `index` is out of bounds.
    pub fn select_candidate(&mut self, index: usize) {
        if index < self.session.candidates.len() {
            self.session.selected = index;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::Candidate;
    use crate::key::{KeyCode, Modifiers};

    /// Create a minimal schema + empty dictionary for testing.
    fn setup_engine_with_schema(config_dir: &std::path::Path, schema_id: &str) {
        let schemas_dir = config_dir.join("schemas").join(schema_id);
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            format!(
                r#"
[meta]
schema_id = "{schema_id}"
name = "Test {schema_id}"

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[translator.pinyin_translator]
dict = "pinyin.dict.toml"
initial_quality = 1.0
"#
            ),
        )
        .unwrap();
        // Create empty dict so translator doesn't crash
        std::fs::write(schemas_dir.join("pinyin.dict.toml"), "").unwrap();
    }

    #[test]
    fn test_engine_new_empty_config() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::new(dir.path()).unwrap();
        // Without any user schemas, the built-in echo schema is active
        assert_eq!(engine.active_schema_id, BUILTIN_ECHO_ID);
        assert!(engine.session.composing.is_empty());
    }

    #[test]
    fn test_engine_echo_schema_commits_directly() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::new(dir.path()).unwrap();
        assert_eq!(engine.active_schema_id, BUILTIN_ECHO_ID);

        // Echo commits printable ASCII immediately
        let result = engine.process_key(KeyEvent::from_char('a'));
        assert!(matches!(result, EngineOutput::Committed { .. }));
        if let EngineOutput::Committed { text } = result {
            assert_eq!(text, "a");
        }
    }

    #[test]
    fn test_engine_echo_schema_passthrough_non_printable() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::new(dir.path()).unwrap();

        // Non-printable keys passthrough in echo mode
        let result = engine.process_key(KeyEvent {
            code: KeyCode::Enter,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Passthrough));
    }

    #[test]
    fn test_engine_toggle_between_default_and_echo() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();
        assert_eq!(engine.active_schema_id, "pinyin");

        // F1 toggles to echo
        let result = engine.process_key(KeyEvent {
            code: KeyCode::F(1),
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Composing(_)));
        assert_eq!(engine.active_schema_id, BUILTIN_ECHO_ID);

        // In echo mode, 'a' commits directly
        let result = engine.process_key(KeyEvent::from_char('a'));
        assert!(matches!(result, EngineOutput::Committed { .. }));

        // F1 toggles back to pinyin
        let result = engine.process_key(KeyEvent {
            code: KeyCode::F(1),
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Composing(_)));
        assert_eq!(engine.active_schema_id, "pinyin");
    }

    #[test]
    fn test_engine_new_with_schema() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");

        let engine = Engine::new(dir.path()).unwrap();
        assert_eq!(engine.active_schema_id, "pinyin");
        assert_eq!(engine.pipeline.processors.len(), 2);
        assert_eq!(engine.pipeline.segmentors.len(), 1);
        assert_eq!(engine.pipeline.translators.len(), 1);
    }

    #[test]
    fn test_engine_session_status() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let engine = Engine::new(dir.path()).unwrap();
        let status = engine.session_status();
        assert!(status.composing.is_empty());
        assert!(status.candidates.is_empty());
    }

    #[test]
    fn test_engine_select_candidate() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();
        engine.session.candidates.push(Candidate::new("a"));
        engine.session.candidates.push(Candidate::new("b"));
        engine.select_candidate(1);
        assert_eq!(engine.session.selected, 1);
    }

    #[test]
    fn test_engine_select_candidate_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();
        engine.session.candidates.push(Candidate::new("a"));
        engine.select_candidate(5);
        assert_eq!(engine.session.selected, 0);
    }

    #[test]
    fn test_engine_process_key_ascii_composer() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        // F1 toggles ascii mode
        let result = engine.process_key(KeyEvent {
            code: KeyCode::F(1),
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Composing(_)));

        // Now in ascii mode, typing 'a' should commit
        let result = engine.process_key(KeyEvent::from_char('a'));
        assert!(matches!(result, EngineOutput::Committed { .. }));
        if let EngineOutput::Committed { text } = result {
            assert_eq!(text, "a");
        }
    }

    #[test]
    fn test_engine_process_key_passthrough_no_composing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        // Typing a lowercase letter should start composing
        let result = engine.process_key(KeyEvent::from_char('n'));
        assert!(matches!(result, EngineOutput::Composing(_)));
        if let EngineOutput::Composing(status) = result {
            assert_eq!(status.composing, "n");
        }
    }

    #[test]
    fn test_engine_process_key_composing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        engine.process_key(KeyEvent::from_char('n'));
        let result = engine.process_key(KeyEvent::from_char('i'));
        assert!(matches!(result, EngineOutput::Composing(_)));
        if let EngineOutput::Composing(status) = result {
            assert_eq!(status.composing, "ni");
        }
    }

    #[test]
    fn test_engine_process_key_uppercase_lowercased() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        let result = engine.process_key(KeyEvent::from_char('N'));
        assert!(matches!(result, EngineOutput::Composing(_)));
        if let EngineOutput::Composing(status) = result {
            assert_eq!(status.composing, "n");
        }
    }

    #[test]
    fn test_engine_process_key_non_alpha_passthrough() {
        let dir = tempfile::tempdir().unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        // Enter without composing should passthrough
        let result = engine.process_key(KeyEvent {
            code: KeyCode::Enter,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Passthrough));
    }

    #[test]
    fn test_engine_process_key_number_with_candidates() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        // Type "ni" to start composing
        engine.process_key(KeyEvent::from_char('n'));
        engine.process_key(KeyEvent::from_char('i'));

        // The candidates should now exist (engine processes them)
        // Typing '1' (as KeyCode::Number) would be processed by key_binder
        let result = engine.process_key(KeyEvent {
            code: KeyCode::Number(1),
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(
            matches!(result, EngineOutput::Committed { .. })
                || matches!(result, EngineOutput::Composing(_))
        );
    }

    #[test]
    fn test_engine_backspace_during_composing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        engine.process_key(KeyEvent::from_char('n'));
        engine.process_key(KeyEvent::from_char('i'));

        let result = engine.process_key(KeyEvent {
            code: KeyCode::BackSpace,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Composing(_)));
        if let EngineOutput::Composing(status) = result {
            assert_eq!(status.composing, "n");
        }
    }

    #[test]
    fn test_engine_escape_during_composing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        engine.process_key(KeyEvent::from_char('n'));
        let result = engine.process_key(KeyEvent {
            code: KeyCode::Escape,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Composing(_)));
        assert!(engine.session.composing.is_empty());
    }

    #[test]
    fn test_engine_enter_during_composing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        setup_engine_with_schema(dir.path(), "pinyin");
        let mut engine = Engine::new(dir.path()).unwrap();

        engine.process_key(KeyEvent::from_char('n'));
        engine.process_key(KeyEvent::from_char('i'));

        let result = engine.process_key(KeyEvent {
            code: KeyCode::Enter,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        });
        assert!(matches!(result, EngineOutput::Committed { .. }));
        if let EngineOutput::Committed { text } = result {
            assert_eq!(text, "ni");
        }
    }

    #[test]
    fn test_engine_activate_schema() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("default.toml"), r#"default_schema = "a""#).unwrap();
        setup_engine_with_schema(dir.path(), "a");
        setup_engine_with_schema(dir.path(), "b");

        let mut engine = Engine::new(dir.path()).unwrap();
        assert_eq!(engine.active_schema_id, "a");

        engine.activate_schema("b").unwrap();
        assert_eq!(engine.active_schema_id, "b");
        assert!(engine.session.composing.is_empty());
    }

    #[test]
    fn test_engine_activate_schema_unknown() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("default.toml"), r#"default_schema = "a""#).unwrap();
        setup_engine_with_schema(dir.path(), "a");

        let mut engine = Engine::new(dir.path()).unwrap();
        let result = engine.activate_schema("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_engine_pipeline_order() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "test""#,
        )
        .unwrap();
        let schemas_dir = dir.path().join("schemas").join("test");
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "test"
name = "Test"

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[translator.pinyin_translator]
initial_quality = 1.0
"#,
        )
        .unwrap();

        let engine = Engine::new(dir.path()).unwrap();
        assert_eq!(engine.pipeline.processors.len(), 2);
        assert_eq!(engine.pipeline.segmentors.len(), 1);
        assert_eq!(engine.pipeline.translators.len(), 1);
    }
}
