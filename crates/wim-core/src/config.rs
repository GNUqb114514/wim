//! Configuration loading system.
//!
//! [`ConfigLoader`] reads `default.toml` from the config directory, scans
//! `schemas/*/schema.toml` for available input schemes, and provides access
//! to the active schema.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::schema::{Schema, BUILTIN_ECHO_ID};
use crate::Result;

/// Top-level configuration deserialized from `default.toml`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct WimConfig {
    /// Schema ID to use as the default (e.g. `default_schema = "pinyin"`).
    #[serde(default)]
    pub default_schema: Option<String>,
    /// Key code for toggling between the default schema and the built-in echo
    /// schema (e.g. `"F1"`, `"Shift"`, `"Control"`). Defaults to F1.
    #[serde(default)]
    pub toggle_key: Option<String>,
    /// Optional explicit list of schemas (alternative to directory scanning).
    #[serde(default)]
    pub schema_list: Vec<SchemaEntry>,
}

/// An entry in the optional explicit schema list.
#[derive(Debug, Clone, Deserialize)]
pub struct SchemaEntry {
    /// Schema identifier.
    pub schema_id: String,
    /// Optional path override for the schema directory.
    pub path: Option<String>,
}

/// Loads and manages input scheme configurations from a config directory.
///
/// Created via [`new`](ConfigLoader::new), which reads `default.toml`,
/// scans `schemas/*/schema.toml`, and always ensures the built-in echo
/// schema is available.  After construction the schema map is populated
/// and [`active_schema`](ConfigLoader::active_schema) is infallible.
#[derive(Debug)]
pub struct ConfigLoader {
    config_dir: PathBuf,
    config: WimConfig,
    schemas: HashMap<String, Schema>,
    /// The ID of the default (user-configured) schema.
    /// Initialised to `BUILTIN_ECHO_ID`; updated during [`load`](ConfigLoader::load).
    default_schema_id: String,
}

impl ConfigLoader {
    /// Create a config loader and load configuration for the given directory.
    ///
    /// Reads `default.toml`, scans `schemas/*/schema.toml`, always inserts
    /// the built-in echo schema, and determines the default schema ID.
    /// Returns [`crate::Error::UnknownSchema`] if `default_schema` is set but
    /// not found.
    pub fn new(config_dir: &Path) -> Result<Self> {
        let mut config = WimConfig::default();
        let mut schemas = HashMap::new();

        let default_path = config_dir.join("default.toml");
        if default_path.exists() {
            let content = std::fs::read_to_string(&default_path)?;
            config = toml::from_str(&content)?;
        }
        Self::scan_schemas_into(&mut schemas, config_dir)?;

        // Always ensure the built-in echo schema is available
        schemas
            .entry(BUILTIN_ECHO_ID.into())
            .or_insert_with(Schema::builtin_echo);

        // Validate default_schema if set
        if let Some(ref id) = config.default_schema {
            if !schemas.contains_key(id) {
                return Err(crate::Error::UnknownSchema(id.clone()));
            }
        }

        // Determine the user's default schema ID
        let default_schema_id = config
            .default_schema
            .clone()
            .or_else(|| {
                schemas
                    .keys()
                    .find(|id| *id != BUILTIN_ECHO_ID)
                    .cloned()
            })
            .unwrap_or_else(|| BUILTIN_ECHO_ID.into());

        Ok(Self {
            config_dir: config_dir.to_path_buf(),
            config,
            schemas,
            default_schema_id,
        })
    }

    /// Scan `schemas/*/schema.toml` and load all valid schemas.
    ///
    /// Schema IDs are derived from the parent directory name rather than from
    /// the file contents, so the filesystem naturally prevents duplicate IDs.
    fn scan_schemas_into(schemas: &mut HashMap<String, Schema>, config_dir: &Path) -> Result<()> {
        let schemas_dir = config_dir.join("schemas");
        if !schemas_dir.exists() {
            return Ok(());
        }
        let entries = std::fs::read_dir(&schemas_dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let schema_file = path.join("schema.toml");
                if schema_file.exists() {
                    let id = match path.file_name().and_then(|n| n.to_str()) {
                        Some(name) => name.to_string(),
                        None => continue,
                    };
                    if id == BUILTIN_ECHO_ID {
                        log::warn!(
                            "Schema ID '{BUILTIN_ECHO_ID}' is reserved, skipping {:?}",
                            schema_file
                        );
                        continue;
                    }
                    match Schema::load(&schema_file) {
                        Ok(mut schema) => {
                            // Use the directory name as the canonical schema ID
                            schema.meta.schema_id = id.clone();
                            schemas.insert(id, schema);
                        }
                        Err(e) => {
                            log::warn!("Failed to load schema from {:?}: {}", schema_file, e);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Return a reference to the parsed `WimConfig`.
    pub fn config(&self) -> &WimConfig {
        &self.config
    }

    /// Return a reference to the loaded schemas map (ID → Schema).
    ///
    /// Includes the built-in echo schema in addition to any user schemas.
    pub fn schemas(&self) -> &HashMap<String, Schema> {
        &self.schemas
    }

    /// Look up a loaded schema by its ID.
    ///
    /// Returns `None` before [`load`](ConfigLoader::load) has been called.
    /// After loading, all user schemas plus the built-in echo schema are
    /// available.
    pub fn get_schema(&self, id: &str) -> Option<&Schema> {
        self.schemas.get(id)
    }

    /// Return the effective default schema determined during
    /// [`new`](ConfigLoader::new).
    pub fn active_schema(&self) -> &Schema {
        self.schemas
            .get(&self.default_schema_id)
            .expect("default_schema_id always present after construction")
    }

    /// Return the default schema ID determined during
    /// [`new`](ConfigLoader::new).
    pub fn default_schema_id(&self) -> &str {
        &self.default_schema_id
    }

    /// Return the config directory path.
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_loader_new_nonexistent() {
        let loader = ConfigLoader::new(Path::new("/tmp/nonexistent_wim_test_dir")).unwrap();
        // Echo schema is always inserted when no user schemas exist
        assert_eq!(loader.schemas().len(), 1);
        assert!(loader.get_schema(BUILTIN_ECHO_ID).is_some());
        assert_eq!(loader.config_dir(), Path::new("/tmp/nonexistent_wim_test_dir"));
        assert_eq!(loader.config().default_schema, None);
    }

    #[test]
    fn test_config_loader_active_schema_defaults_to_echo() {
        let loader = ConfigLoader::new(Path::new("/tmp/nonexistent_wim_test_dir")).unwrap();
        let active = loader.active_schema();
        assert_eq!(active.schema_id(), BUILTIN_ECHO_ID);
    }

    #[test]
    fn test_config_loader_get_schema_nonexistent() {
        let loader = ConfigLoader::new(Path::new("/tmp/nonexistent_wim_test_dir")).unwrap();
        assert!(loader.get_schema("pinyin").is_none());
    }

    #[test]
    fn test_config_loader_default_schema_not_found_is_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "nonexistent""#,
        )
        .unwrap();
        let schemas_dir = dir.path().join("schemas");
        std::fs::create_dir_all(&schemas_dir).unwrap();

        let err = ConfigLoader::new(dir.path()).unwrap_err();
        assert!(
            matches!(err, crate::Error::UnknownSchema(ref id) if id == "nonexistent"),
            "expected UnknownSchema, got {err:?}"
        );
    }

    #[test]
    fn test_config_loader_load_with_schema() {
        let dir = tempfile::tempdir().unwrap();
        let schemas_dir = dir.path().join("schemas").join("pinyin");
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "pinyin"
name = "拼音输入"

[engine]
processors = ["ascii_composer"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        // User schema + echo
        assert_eq!(loader.schemas().len(), 2);
        assert!(loader.get_schema("pinyin").is_some());
        assert_eq!(
            loader.get_schema("pinyin").unwrap().display_name(),
            "拼音输入"
        );
    }

    #[test]
    fn test_config_loader_active_schema_from_default() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        let schemas_dir = dir.path().join("schemas").join("pinyin");
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "pinyin"
name = "拼音"

[engine]
processors = []
segmentors = []
translators = []
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        let active = loader.active_schema();
        assert_eq!(active.schema_id(), "pinyin");
    }

    #[test]
    fn test_config_loader_active_schema_first_if_no_default() {
        let dir = tempfile::tempdir().unwrap();
        let schemas_dir = dir.path().join("schemas");
        std::fs::create_dir_all(&schemas_dir.join("a")).unwrap();
        std::fs::write(
            schemas_dir.join("a").join("schema.toml"),
            r#"
[meta]
schema_id = "a"
name = "A"

[engine]
processors = []
segmentors = []
translators = []
"#,
        )
        .unwrap();
        std::fs::create_dir_all(&schemas_dir.join("b")).unwrap();
        std::fs::write(
            schemas_dir.join("b").join("schema.toml"),
            r#"
[meta]
schema_id = "b"
name = "B"

[engine]
processors = []
segmentors = []
translators = []
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        let active = loader.active_schema();
        // Should return first non-echo schema
        assert!(["a", "b"].contains(&active.schema_id()));
    }

    #[test]
    fn test_config_loader_multiple_schemas() {
        let dir = tempfile::tempdir().unwrap();
        let schemas_dir = dir.path().join("schemas");
        for id in &["a", "b", "c"] {
            let schema_dir = schemas_dir.join(id);
            std::fs::create_dir_all(&schema_dir).unwrap();
            std::fs::write(
                schema_dir.join("schema.toml"),
                format!(
                    r#"
[meta]
schema_id = "{id}"
name = "{id}"

[engine]
processors = []
segmentors = []
translators = []
"#
                ),
            )
            .unwrap();
        }

        let loader = ConfigLoader::new(dir.path()).unwrap();
        // 3 user schemas + 1 echo
        assert_eq!(loader.schemas().len(), 4);
    }

    #[test]
    fn test_config_loader_load_with_broken_schema() {
        let dir = tempfile::tempdir().unwrap();
        let schemas_dir = dir.path().join("schemas").join("broken");
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "broken"
name = "Broken

[engine]
processors = []
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        // Broken schema is silently skipped; echo is still available
        assert_eq!(loader.schemas().len(), 1);
        assert!(loader.get_schema(BUILTIN_ECHO_ID).is_some());
    }

    #[test]
    fn test_config_loader_echo_schema_always_available() {
        let dir = tempfile::tempdir().unwrap();
        let loader = ConfigLoader::new(dir.path()).unwrap();
        let echo = loader.get_schema(BUILTIN_ECHO_ID).unwrap();
        assert_eq!(echo.schema_id(), BUILTIN_ECHO_ID);
        assert_eq!(echo.display_name(), "Echo Input");
    }

    #[test]
    fn test_config_loader_reserved_id_skipped_in_scan() {
        let dir = tempfile::tempdir().unwrap();
        let schemas_dir = dir.path().join("schemas").join(BUILTIN_ECHO_ID);
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "builtin_echo"
name = "User Echo"

[engine]
processors = []
segmentors = []
translators = []
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        // Only the built-in echo, user's "builtin_echo" was skipped
        assert_eq!(loader.schemas().len(), 1);
        let echo = loader.get_schema(BUILTIN_ECHO_ID).unwrap();
        // Should be the built-in one, not the user's
        assert_eq!(echo.display_name(), "Echo Input");
    }

    #[test]
    fn test_config_loader_default_schema_id_echo() {
        let dir = tempfile::tempdir().unwrap();
        let loader = ConfigLoader::new(dir.path()).unwrap();
        // No user schemas → default is echo
        assert_eq!(loader.default_schema_id(), BUILTIN_ECHO_ID);
    }

    #[test]
    fn test_config_loader_default_schema_id_user() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("default.toml"),
            r#"default_schema = "pinyin""#,
        )
        .unwrap();
        let schemas_dir = dir.path().join("schemas").join("pinyin");
        std::fs::create_dir_all(&schemas_dir).unwrap();
        std::fs::write(
            schemas_dir.join("schema.toml"),
            r#"
[meta]
schema_id = "pinyin"
name = "拼音"

[engine]
processors = []
segmentors = []
translators = []
"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(dir.path()).unwrap();
        assert_eq!(loader.default_schema_id(), "pinyin");
    }
}
