//! Processing context passed to pipeline components.
//!
//! [`Context`] holds a clone of the active [`Schema`]
//! and the schema directory path, providing components with access to
//! scheme metadata and dictionary file locations.

use std::path::PathBuf;

use crate::schema::Schema;

/// Processing context passed to pipeline components.
///
/// Holds a clone of the active schema and the path to its schema directory,
/// giving components access to scheme metadata and dictionary files.
#[derive(Debug, Clone)]
pub struct Context {
    /// The active schema definition.
    pub schema: Schema,
    /// Path to the schema's directory (e.g. `~/.config/wim/schemas/pinyin`).
    pub schema_dir: PathBuf,
}

impl Context {
    /// Create a new context.
    pub fn new(schema: Schema, schema_dir: PathBuf) -> Self {
        Self { schema, schema_dir }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{EngineConfig, SchemaMeta};
    use std::collections::HashMap;

    fn make_test_schema() -> Schema {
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
        }
    }

    #[test]
    fn test_context_new() {
        let schema = make_test_schema();
        let ctx = Context::new(schema.clone(), PathBuf::from("/tmp/test"));
        assert_eq!(ctx.schema.schema_id(), "test");
        assert_eq!(ctx.schema_dir, PathBuf::from("/tmp/test"));
    }

    #[test]
    fn test_context_clone() {
        let schema = make_test_schema();
        let ctx = Context::new(schema.clone(), PathBuf::from("/tmp/a"));
        let cloned = ctx.clone();
        assert_eq!(cloned.schema.schema_id(), "test");
        assert_eq!(cloned.schema_dir, PathBuf::from("/tmp/a"));
    }

    #[test]
    fn test_context_different_dirs() {
        let schema = make_test_schema();
        let ctx1 = Context::new(schema.clone(), PathBuf::from("/tmp/a"));
        let ctx2 = Context::new(schema, PathBuf::from("/tmp/b"));
        assert_ne!(ctx1.schema_dir, ctx2.schema_dir);
    }
}
