//! [`PinyinTranslator`] for converting pinyin segments to candidates.
//!
//! Maintains a main `TrieDict` (loaded from a TOML dictionary file) and a
//! separate user `TrieDict` for learned entries. User entries receive a
//! +1.0 quality boost. Candidates from both dicts are merged and sorted.

use std::path::PathBuf;

use super::Component;
use crate::candidate::{Candidate, Segment, sort_candidates};
use crate::component::translator::Translator;
use crate::context::Context;
use crate::dict::Dictionary;
use crate::dict::trie::TrieDict;
use crate::session::CommitEntry;

/// A translator that looks up pinyin segments in a trie dictionary.
///
/// Maintains a main dictionary (loaded from a TOML file) and a separate
/// user dictionary for learned entries. User entries receive a +1.0 quality
/// boost. Candidates from both sources are merged and sorted.
#[derive(Debug)]
pub struct PinyinTranslator {
    /// Main dictionary loaded from the schema's dict file.
    dict: TrieDict,
    /// In-memory user dictionary for learned entries.
    user_dict: TrieDict,
    /// Base quality multiplier applied to all dictionary entries.
    initial_quality: f64,
}

impl PinyinTranslator {
    /// Create a new `PinyinTranslator`.
    ///
    /// Loads the dictionary from `dict_path` (TOML format) if the file
    /// exists; otherwise starts with an empty dictionary.
    pub fn new(dict_path: &PathBuf, initial_quality: f64) -> Self {
        let dict = if dict_path.exists() {
            TrieDict::load(dict_path).unwrap_or_default()
        } else {
            TrieDict::new()
        };
        Self {
            dict,
            user_dict: TrieDict::new(),
            initial_quality,
        }
    }

    /// Immutable access to the main dictionary.
    pub fn dict(&self) -> &TrieDict {
        &self.dict
    }

    /// Mutable access to the main dictionary.
    pub fn dict_mut(&mut self) -> &mut TrieDict {
        &mut self.dict
    }

    /// Immutable access to the user dictionary.
    pub fn user_dict(&self) -> &TrieDict {
        &self.user_dict
    }

    /// Mutable access to the user dictionary.
    pub fn user_dict_mut(&mut self) -> &mut TrieDict {
        &mut self.user_dict
    }
}

impl Component for PinyinTranslator {
    fn name(&self) -> &'static str {
        "pinyin_translator"
    }
}

impl Translator for PinyinTranslator {
    fn learn(&mut self, entry: &CommitEntry) {
        self.user_dict.learn(entry);
    }

    fn translate(&self, _ctx: &Context, segment: &Segment) -> Vec<Candidate> {
        let mut candidates: Vec<Candidate> = self
            .dict
            .lookup(&segment.text)
            .into_iter()
            .map(|e| Candidate {
                text: e.text,
                comment: Some(e.code.clone()),
                quality: e.weight * self.initial_quality,
                is_user: e.is_user,
            })
            .collect();

        let user_candidates: Vec<Candidate> = self
            .user_dict
            .lookup(&segment.text)
            .into_iter()
            .map(|e| Candidate {
                text: e.text,
                comment: Some(e.code.clone()),
                quality: e.weight * self.initial_quality + 1.0,
                is_user: true,
            })
            .collect();

        candidates.extend(user_candidates);
        sort_candidates(&mut candidates);
        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{EngineConfig, Schema, SchemaMeta};
    use std::collections::HashMap;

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
    fn test_translate_empty_dict() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        let segment = Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_translate_with_dict() {
        let dir = tempfile::tempdir().unwrap();
        let dict_path = dir.path().join("test.dict.toml");
        std::fs::write(
            &dict_path,
            r#"
[[entry]]
code = "ni"
text = "你"
weight = 100.0

[[entry]]
code = "ni"
text = "尼"
weight = 50.0
"#,
        )
        .unwrap();

        let translator = PinyinTranslator::new(&dict_path, 1.0);
        let segment = Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert_eq!(candidates.len(), 2);
        // Higher quality first
        assert_eq!(candidates[0].text, "你");
        assert_eq!(candidates[1].text, "尼");
        assert!(!candidates[0].is_user);
        assert!(!candidates[1].is_user);
    }

    #[test]
    fn test_translate_with_custom_initial_quality() {
        let dir = tempfile::tempdir().unwrap();
        let dict_path = dir.path().join("test.dict.toml");
        std::fs::write(
            &dict_path,
            r#"
[[entry]]
code = "ni"
text = "你"
weight = 100.0
"#,
        )
        .unwrap();

        let translator = PinyinTranslator::new(&dict_path, 2.0);
        let segment = Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].quality, 200.0);
    }

    #[test]
    fn test_translate_user_dict_boosted() {
        let mut translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        // User dict: quality = 5.0 * 1.0 + 1.0 = 6.0
        // Dict: quality = 2.0 * 1.0 = 2.0
        translator.dict_mut().insert("ni", "你".into(), 2.0, false);
        translator
            .user_dict_mut()
            .insert("ni", "你".into(), 5.0, true);

        let segment = Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert!(!candidates.is_empty());
        // User entry should be first due to boost
        assert!(candidates[0].is_user);
        assert_eq!(candidates[0].text, "你");
    }

    #[test]
    fn test_translate_multiple_codes() {
        let dir = tempfile::tempdir().unwrap();
        let dict_path = dir.path().join("test.dict.toml");
        std::fs::write(
            &dict_path,
            r#"
[[entry]]
code = "hao"
text = "好"
weight = 100.0

[[entry]]
code = "hao"
text = "号"
weight = 80.0
"#,
        )
        .unwrap();

        let translator = PinyinTranslator::new(&dict_path, 1.0);
        let segment = Segment {
            start: 0,
            end: 3,
            text: "hao".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].text, "好");
        assert_eq!(candidates[1].text, "号");
    }

    #[test]
    fn test_translate_code_not_in_dict() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        let segment = Segment {
            start: 0,
            end: 6,
            text: "xyzabc".into(),
        };
        let candidates = translator.translate(&dummy_ctx(), &segment);
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_learn_adds_to_user_dict() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        let entry = CommitEntry {
            text: "你好".into(),
            code: "nihao".into(),
            timestamp: 0,
        };
        let mut t = translator;
        t.learn(&entry);
        let segment = Segment {
            start: 0,
            end: 5,
            text: "nihao".into(),
        };
        let candidates = t.translate(&dummy_ctx(), &segment);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].is_user);
        assert_eq!(candidates[0].text, "你好");
    }

    #[test]
    fn test_learn_empty_code_does_nothing() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        let entry = CommitEntry {
            text: "test".into(),
            code: "".into(),
            timestamp: 0,
        };
        let mut t = translator;
        t.learn(&entry);
        let segment = Segment {
            start: 0,
            end: 0,
            text: "".into(),
        };
        let candidates = t.translate(&dummy_ctx(), &segment);
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_translate_after_learn() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        let mut t = translator;
        t.dict_mut().insert("ni", "你".into(), 100.0, false);
        t.user_dict_mut().insert("ni", "你".into(), 50.0, true);

        let segment = Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        };
        let candidates = t.translate(&dummy_ctx(), &segment);
        assert_eq!(candidates.len(), 2);
        // User entry has quality 50*1.0 + 1.0 = 51.0, dict entry has 100.0
        // So dict entry should be first (higher quality)
        assert!(!candidates[0].is_user);
        assert_eq!(candidates[0].text, "你");
    }

    #[test]
    fn test_component_name() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        assert_eq!(translator.name(), "pinyin_translator");
    }

    #[test]
    fn test_dict_accessors() {
        let translator = PinyinTranslator::new(&PathBuf::from("/nonexistent"), 1.0);
        assert!(translator.dict().lookup("ni").is_empty());
        assert!(translator.user_dict().lookup("ni").is_empty());
    }
}
