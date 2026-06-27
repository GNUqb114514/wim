//! Input scheme (schema) deserialization from TOML files.
//!
//! A [`Schema`] defines the meta information, engine component lists,
//! switches, and translator configurations for an input method scheme.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

/// Reserved schema ID for the built-in echo schema.
pub const BUILTIN_ECHO_ID: &str = "builtin_echo";

/// Metadata section of an input scheme schema.
#[derive(Debug, Clone, Deserialize)]
pub struct SchemaMeta {
    /// Unique identifier for the schema (e.g. "pinyin").
    pub schema_id: String,
    /// Human-readable display name (e.g. "拼音输入").
    pub name: String,
    /// Optional version string.
    pub version: Option<String>,
}

/// Lists of component names that make up the processing pipeline.
#[derive(Debug, Clone, Deserialize)]
pub struct EngineConfig {
    /// Names of processors to register, in order (e.g. `["ascii_composer", "key_binder"]`).
    pub processors: Vec<String>,
    /// Names of segmentors to register (e.g. `["pinyin_segmentor"]`).
    pub segmentors: Vec<String>,
    /// Names of translators to register (e.g. `["pinyin_translator"]`).
    pub translators: Vec<String>,
}

/// A toggleable switch option (e.g. ASCII mode, full-shape).
#[derive(Debug, Clone, Deserialize)]
pub struct SwitchOption {
    /// Labels for each option state (e.g. `["Chinese", "Latin"]`).
    pub options: Vec<String>,
    /// Index to reset to when switching schemas.
    pub reset: Option<usize>,
}

/// A complete input scheme definition deserialized from a TOML schema file.
#[derive(Debug, Clone, Deserialize)]
pub struct Schema {
    /// The `[meta]` section.
    #[serde(rename = "meta")]
    pub meta: SchemaMeta,
    /// The `[engine]` section listing component names.
    #[serde(rename = "engine")]
    pub engine: EngineConfig,
    /// The `[switches]` section with toggle options.
    #[serde(default)]
    pub switches: HashMap<String, SwitchOption>,
    /// Catch-all for `[translator.*]` sections via `#[serde(flatten)]`.
    ///
    /// TOML `[translator.pinyin_translator]` becomes the nested map
    /// `{"translator": {"pinyin_translator": {...}}}`.
    #[serde(flatten)]
    pub translator_configs: HashMap<String, toml::Value>,
}

impl Schema {
    /// Load and deserialize a schema from a TOML file.
    pub fn load(path: &Path) -> crate::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let schema: Schema = toml::from_str(&content)?;
        Ok(schema)
    }

    /// Create the built-in echo schema that immediately commits
    /// printable ASCII characters (no IME composition).
    pub fn builtin_echo() -> Self {
        Self {
            meta: SchemaMeta {
                schema_id: BUILTIN_ECHO_ID.into(),
                name: "Echo Input".into(),
                version: None,
            },
            engine: EngineConfig {
                processors: vec!["echo".into()],
                segmentors: vec![],
                translators: vec![],
            },
            switches: HashMap::new(),
            translator_configs: HashMap::new(),
        }
    }

    /// Return the schema's unique identifier.
    pub fn schema_id(&self) -> &str {
        &self.meta.schema_id
    }

    /// Return the schema's human-readable display name.
    pub fn display_name(&self) -> &str {
        &self.meta.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schema_deserialize_full() {
        let toml_str = r#"
[meta]
schema_id = "pinyin"
name = "拼音输入"
version = "0.1.0"

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[switches]
ascii_mode = { options = ["中文", "西文"], reset = 0 }

[translator.pinyin_translator]
dict = "pinyin.dict.toml"
initial_quality = 1.0
"#;
        let schema: Schema = toml::from_str(toml_str).unwrap();
        assert_eq!(schema.meta.schema_id, "pinyin");
        assert_eq!(schema.meta.name, "拼音输入");
        assert_eq!(schema.meta.version, Some("0.1.0".into()));
        assert_eq!(
            schema.engine.processors,
            vec!["ascii_composer", "key_binder"]
        );
        assert_eq!(schema.engine.segmentors, vec!["pinyin_segmentor"]);
        assert_eq!(schema.engine.translators, vec!["pinyin_translator"]);
        assert!(schema.switches.contains_key("ascii_mode"));
        assert_eq!(
            schema.switches["ascii_mode"].options,
            vec!["中文".to_string(), "西文".to_string()]
        );
        assert_eq!(schema.switches["ascii_mode"].reset, Some(0));
    }

    #[test]
    fn test_schema_minimal() {
        let toml_str = r#"
[meta]
schema_id = "test"
name = "Test Schema"

[engine]
processors = []
segmentors = []
translators = []
"#;
        let schema: Schema = toml::from_str(toml_str).unwrap();
        assert_eq!(schema.schema_id(), "test");
        assert_eq!(schema.display_name(), "Test Schema");
        assert!(schema.meta.version.is_none());
        assert!(schema.switches.is_empty());
        assert!(schema.translator_configs.is_empty());
    }

    #[test]
    fn test_schema_no_switches() {
        let toml_str = r#"
[meta]
schema_id = "simple"
name = "Simple"

[engine]
processors = ["ascii_composer"]
segmentors = []
translators = []
"#;
        let schema: Schema = toml::from_str(toml_str).unwrap();
        assert!(schema.switches.is_empty());
    }

    #[test]
    fn test_schema_multiple_switches() {
        let toml_str = r#"
[meta]
schema_id = "multi"
name = "Multi"

[engine]
processors = []
segmentors = []
translators = []

[switches]
ascii_mode = { options = ["中文", "西文"], reset = 0 }
full_shape = { options = ["半角", "全角"], reset = 1 }
"#;
        let schema: Schema = toml::from_str(toml_str).unwrap();
        assert_eq!(schema.switches.len(), 2);
        assert_eq!(schema.switches["full_shape"].options, vec!["半角", "全角"]);
        assert_eq!(schema.switches["full_shape"].reset, Some(1));
    }

    #[test]
    fn test_schema_default_switches() {
        let toml_str = r#"
[meta]
schema_id = "no_switches"
name = "No Switches"

[engine]
processors = []
segmentors = []
translators = []
"#;
        let schema: Schema = toml::from_str(toml_str).unwrap();
        assert!(schema.switches.is_empty());
    }

    #[test]
    fn test_schema_load_from_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("schema.toml");
        std::fs::write(
            &path,
            r#"
[meta]
schema_id = "file_test"
name = "File Test"

[engine]
processors = ["ascii_composer"]
segmentors = []
translators = []
"#,
        )
        .unwrap();
        let schema = Schema::load(&path).unwrap();
        assert_eq!(schema.schema_id(), "file_test");
        assert_eq!(schema.display_name(), "File Test");
    }
}
