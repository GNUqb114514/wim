//! [`TrieDict`] — a prefix-tree (trie) dictionary implementation.
//!
//! Supports exact-match [`lookup`](Dictionary::lookup) and
//! [`prefix_search`](TrieDict::prefix_search). Loads from TOML (`[[entry]]`
//! format) or TSV (`code\ttext\tweight` format). Saves to TSV.
//!
//! The [`learn`](Dictionary::learn) method inserts entries with weight 0.5
//! and marks them as user entries.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::Result;
use crate::dict::{DictEntry, Dictionary};
use crate::session::CommitEntry;

/// A single node in the prefix tree.
#[derive(Debug, Clone)]
struct TrieNode {
    /// Child nodes keyed by the next character of the code.
    children: HashMap<char, TrieNode>,
    /// Entries that end at this node (i.e. exact matches for the path).
    entries: Vec<DictEntry>,
}

impl TrieNode {
    fn new() -> Self {
        Self {
            children: HashMap::new(),
            entries: Vec::new(),
        }
    }
}

/// A prefix-tree (trie) dictionary.
///
/// Supports exact-match lookup and prefix search. Loads from TOML
/// (`[[entry]]` format) or TSV (`code\ttext\tweight`).
#[derive(Debug)]
pub struct TrieDict {
    root: TrieNode,
}

/// A single entry in a TOML dictionary file.
#[derive(Debug, Deserialize)]
struct DictFileEntry {
    code: String,
    text: String,
    weight: f64,
}

/// Top-level structure for TOML dictionary files.
#[derive(Debug, Deserialize)]
struct DictFile {
    entry: Vec<DictFileEntry>,
}

impl TrieDict {
    /// Create an empty `TrieDict`.
    pub fn new() -> Self {
        Self {
            root: TrieNode::new(),
        }
    }

    /// Load a dictionary from a file (TOML or TSV format based on extension).
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

        let mut dict = Self::new();

        if ext == "toml" {
            let file: DictFile = toml::from_str(&content)?;
            for entry in file.entry {
                dict.insert(&entry.code, entry.text, entry.weight, false);
            }
        } else {
            for line in content.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 3 {
                    let code = parts[0].trim();
                    let text = parts[1].trim();
                    let weight: f64 = parts[2].trim().parse().unwrap_or(0.0);
                    dict.insert(code, text.to_string(), weight, false);
                }
            }
        }

        Ok(dict)
    }

    /// Insert a single entry into the trie.
    pub fn insert(&mut self, code: &str, text: String, weight: f64, is_user: bool) {
        let mut node = &mut self.root;
        for ch in code.chars() {
            node = node.children.entry(ch).or_insert_with(TrieNode::new);
        }
        node.entries.push(DictEntry {
            text,
            code: code.to_string(),
            weight,
            is_user,
        });
    }

    /// Find all entries whose code starts with the given prefix.
    pub fn prefix_search(&self, prefix: &str) -> Vec<DictEntry> {
        let mut node = &self.root;
        for ch in prefix.chars() {
            match node.children.get(&ch) {
                Some(n) => node = n,
                None => return Vec::new(),
            }
        }
        let mut results = Vec::new();
        collect_all(node, &mut results);
        results
    }
}

/// Recursively collect all entries from a node and its descendants.
fn collect_all(node: &TrieNode, results: &mut Vec<DictEntry>) {
    results.extend(node.entries.iter().cloned());
    for child in node.children.values() {
        collect_all(child, results);
    }
}

impl Default for TrieDict {
    fn default() -> Self {
        Self::new()
    }
}

impl Dictionary for TrieDict {
    /// Exact-match lookup: returns entries at the node reached by `code`.
    fn lookup(&self, code: &str) -> Vec<DictEntry> {
        let mut node = &self.root;
        for ch in code.chars() {
            match node.children.get(&ch) {
                Some(n) => node = n,
                None => return Vec::new(),
            }
        }
        node.entries.clone()
    }

    /// Reverse lookup: currently not implemented (returns empty).
    fn reverse_lookup(&self, _text: &str) -> Vec<String> {
        Vec::new()
    }

    /// Learn from a committed entry by inserting with weight 0.5 and
    /// `is_user = true`. No-op if the code is empty.
    fn learn(&mut self, entry: &CommitEntry) {
        if !entry.code.is_empty() {
            self.insert(&entry.code, entry.text.clone(), 0.5, true);
        }
    }

    /// Save all entries to a TSV file (code, text, weight).
    fn save(&self, path: &Path) -> Result<()> {
        let mut content = String::from("# User dictionary\n# code\\ttext\\tweight\n");
        let mut entries = Vec::new();
        collect_all_for_save(&self.root, &mut entries);
        for entry in &entries {
            content.push_str(&format!(
                "{}\t{}\t{}\n",
                entry.code, entry.text, entry.weight
            ));
        }
        std::fs::write(path, content)?;
        Ok(())
    }
}

/// Recursively collect all entries for saving.
fn collect_all_for_save(node: &TrieNode, results: &mut Vec<DictEntry>) {
    results.extend(node.entries.iter().cloned());
    for child in node.children.values() {
        collect_all_for_save(child, results);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trie_dict_new() {
        let dict = TrieDict::new();
        assert!(dict.lookup("anything").is_empty());
    }

    #[test]
    fn test_trie_dict_default() {
        let dict = TrieDict::default();
        assert!(dict.lookup("test").is_empty());
    }

    #[test]
    fn test_trie_dict_insert_and_lookup() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        let entries = dict.lookup("ni");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text, "你");
        assert_eq!(entries[0].code, "ni");
        assert_eq!(entries[0].weight, 100.0);
        assert!(!entries[0].is_user);
    }

    #[test]
    fn test_trie_dict_lookup_nonexistent() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        let entries = dict.lookup("hao");
        assert!(entries.is_empty());
    }

    #[test]
    fn test_trie_dict_insert_multiple_same_code() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        dict.insert("ni", "尼".into(), 80.0, false);
        let entries = dict.lookup("ni");
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn test_trie_dict_insert_multiple_codes() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        dict.insert("hao", "好".into(), 100.0, false);
        assert_eq!(dict.lookup("ni").len(), 1);
        assert_eq!(dict.lookup("hao").len(), 1);
    }

    #[test]
    fn test_trie_dict_prefix_search() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        dict.insert("ni", "尼".into(), 80.0, false);
        dict.insert("nihao", "你好".into(), 200.0, false);
        let results = dict.prefix_search("ni");
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_trie_dict_prefix_search_empty() {
        let dict = TrieDict::new();
        let results = dict.prefix_search("");
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_trie_dict_prefix_search_nonexistent() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        let results = dict.prefix_search("x");
        assert!(results.is_empty());
    }

    #[test]
    fn test_trie_dict_prefix_search_whole_word() {
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        let results = dict.prefix_search("ni");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text, "你");
    }

    #[test]
    fn test_trie_dict_load_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.toml");
        std::fs::write(
            &path,
            r#"
[[entry]]
code = "ni"
text = "你"
weight = 100.0

[[entry]]
code = "hao"
text = "好"
weight = 90.0
"#,
        )
        .unwrap();

        let dict = TrieDict::load(&path).unwrap();
        let ni_entries = dict.lookup("ni");
        assert_eq!(ni_entries.len(), 1);
        assert_eq!(ni_entries[0].text, "你");

        let hao_entries = dict.lookup("hao");
        assert_eq!(hao_entries.len(), 1);
        assert_eq!(hao_entries[0].text, "好");
    }

    #[test]
    fn test_trie_dict_load_tsv() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.txt");
        std::fs::write(&path, "# comment line\nni\t你\t100.0\nhao\t好\t90.0\n").unwrap();

        let dict = TrieDict::load(&path).unwrap();
        let ni_entries = dict.lookup("ni");
        assert_eq!(ni_entries.len(), 1);
        assert_eq!(ni_entries[0].text, "你");
        assert_eq!(ni_entries[0].weight, 100.0);
    }

    #[test]
    fn test_trie_dict_load_tsv_empty_lines_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.txt");
        std::fs::write(&path, "ni\t你\t100.0\n\nhao\t好\t90.0\n").unwrap();

        let dict = TrieDict::load(&path).unwrap();
        assert_eq!(dict.lookup("ni").len(), 1);
        assert_eq!(dict.lookup("hao").len(), 1);
    }

    #[test]
    fn test_trie_dict_load_tsv_too_few_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.txt");
        std::fs::write(&path, "ni\t你\nhao\t好\t90.0\n").unwrap();

        let dict = TrieDict::load(&path).unwrap();
        // First line has only 2 fields, should be skipped
        assert!(dict.lookup("ni").is_empty());
        assert_eq!(dict.lookup("hao").len(), 1);
    }

    #[test]
    fn test_trie_dict_load_tsv_invalid_weight() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dict.txt");
        std::fs::write(&path, "ni\t你\tnot_a_number\nhao\t好\t90.0\n").unwrap();

        let dict = TrieDict::load(&path).unwrap();
        // Invalid weight should default to 0.0
        let ni_entries = dict.lookup("ni");
        assert_eq!(ni_entries[0].weight, 0.0);
        assert_eq!(dict.lookup("hao").len(), 1);
    }

    #[test]
    fn test_trie_dict_learn() {
        let mut dict = TrieDict::new();
        let entry = CommitEntry {
            text: "你好".into(),
            code: "nihao".into(),
            timestamp: 0,
        };
        dict.learn(&entry);
        let entries = dict.lookup("nihao");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text, "你好");
        assert!(entries[0].is_user);
        assert_eq!(entries[0].weight, 0.5);
    }

    #[test]
    fn test_trie_dict_learn_empty_code() {
        let mut dict = TrieDict::new();
        let entry = CommitEntry {
            text: "test".into(),
            code: "".into(),
            timestamp: 0,
        };
        dict.learn(&entry);
        // Should not insert if code is empty
        assert!(dict.lookup("").is_empty());
    }

    #[test]
    fn test_trie_dict_reverse_lookup() {
        let dict = TrieDict::new();
        let results = dict.reverse_lookup("你");
        assert!(results.is_empty());
    }

    #[test]
    fn test_trie_dict_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saved_dict.txt");
        let mut dict = TrieDict::new();
        dict.insert("ni", "你".into(), 100.0, false);
        dict.save(&path).unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("ni\t你\t100"));
        assert!(content.contains("# User dictionary"));
    }

    #[test]
    fn test_trie_dict_insert_deep_trie() {
        let mut dict = TrieDict::new();
        dict.insert("zhongguo", "中国".into(), 200.0, false);
        let entries = dict.lookup("zhongguo");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text, "中国");
    }

    #[test]
    fn test_trie_dict_lookup_partial_code() {
        let mut dict = TrieDict::new();
        dict.insert("nihaoma", "你好吗".into(), 300.0, false);
        // Lookup for "ni" should return empty (exact match only)
        let entries = dict.lookup("ni");
        assert!(entries.is_empty());
    }
}
