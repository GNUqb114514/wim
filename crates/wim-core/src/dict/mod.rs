//! Dictionary system for storing and looking up word entries.
//!
//! Defines the [`Dictionary`] trait and provides two implementations:
//! - [`TrieDict`](trie::TrieDict) — prefix-tree dictionary (ideal for pinyin)
//! - [`TableDict`](table::TableDict) — exact-match table dictionary (stub)

pub mod table;
pub mod trie;

use std::path::Path;

use crate::Result;
use crate::session::CommitEntry;

/// A single entry in a dictionary.
#[derive(Debug, Clone)]
pub struct DictEntry {
    /// The output text (e.g. "你").
    pub text: String,
    /// The input code (e.g. "ni").
    pub code: String,
    /// Quality / frequency weight for ranking.
    pub weight: f64,
    /// Whether this entry comes from the user dictionary.
    pub is_user: bool,
}

/// Trait for dictionary implementations.
///
/// Supports lookup, reverse lookup, learning (user entry insertion), and
/// persistence.
pub trait Dictionary: std::fmt::Debug + Send + Sync {
    /// Look up entries by input code (exact match).
    fn lookup(&self, code: &str) -> Vec<DictEntry>;
    /// Reverse-lookup codes by output text.
    fn reverse_lookup(&self, text: &str) -> Vec<String>;
    /// Insert a committed entry into the user dictionary.
    fn learn(&mut self, entry: &CommitEntry);
    /// Persist the dictionary to a file.
    fn save(&self, path: &Path) -> Result<()>;
}
