//! [`TableDict`] — a stub code-table dictionary implementation.
//!
//! All methods are no-ops returning empty results. This is a placeholder
//! for future exact-match table support (e.g., for wubi or cangjie).

use std::path::Path;

use crate::Result;
use crate::dict::{DictEntry, Dictionary};
use crate::session::CommitEntry;

/// A stub code-table dictionary (all methods are no-ops).
///
/// Placeholder for future exact-match table support (e.g. for wubi or
/// cangjie input methods).
#[derive(Debug)]
pub struct TableDict;

impl TableDict {
    /// Create a new empty `TableDict`.
    pub fn new() -> Self {
        Self
    }

    /// "Load" a table dictionary from a path (always returns an empty dict).
    pub fn load(_path: &Path) -> Result<Self> {
        Ok(Self)
    }
}

impl Default for TableDict {
    fn default() -> Self {
        Self::new()
    }
}

impl Dictionary for TableDict {
    /// Stub: always returns an empty Vec.
    fn lookup(&self, _code: &str) -> Vec<DictEntry> {
        Vec::new()
    }

    /// Stub: always returns an empty Vec.
    fn reverse_lookup(&self, _text: &str) -> Vec<String> {
        Vec::new()
    }

    /// Stub: no-op.
    fn learn(&mut self, _entry: &CommitEntry) {}

    /// Stub: no-op (file is not created).
    fn save(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::CommitEntry;

    #[test]
    fn test_table_dict_new() {
        let dict = TableDict::new();
        assert!(dict.lookup("any").is_empty());
    }

    #[test]
    fn test_table_dict_default() {
        let dict = TableDict::default();
        assert!(dict.lookup("test").is_empty());
    }

    #[test]
    fn test_table_dict_load() {
        let dict = TableDict::load(Path::new("/nonexistent")).unwrap();
        assert!(dict.lookup("any").is_empty());
    }

    #[test]
    fn test_table_dict_lookup() {
        let dict = TableDict::new();
        let entries = dict.lookup("ni");
        assert!(entries.is_empty());
        assert_eq!(entries.len(), 0);
    }

    #[test]
    fn test_table_dict_reverse_lookup() {
        let dict = TableDict::new();
        let codes = dict.reverse_lookup("你");
        assert!(codes.is_empty());
    }

    #[test]
    fn test_table_dict_learn() {
        let mut dict = TableDict::new();
        let entry = CommitEntry {
            text: "你".into(),
            code: "ni".into(),
            timestamp: 0,
        };
        dict.learn(&entry);
        // Should not panic and should not change anything
        assert!(dict.lookup("ni").is_empty());
    }

    #[test]
    fn test_table_dict_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.txt");
        let result = TableDict::new().save(&path);
        assert!(result.is_ok());
        // File should not be created (save is no-op)
        assert!(!path.exists());
    }
}
