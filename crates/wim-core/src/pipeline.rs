//! Processing pipeline that chains component trait objects.
//!
//! A [`Pipeline`] holds ordered lists of processors, segmentors, and translators.
//! Processors run first (first to accept the key wins), then segmentors split
//! the composing text, and finally translators produce candidates for each segment.

use std::fmt::Debug;

use crate::candidate::{Candidate, Segment};
use crate::component::processor::{ProcessResult, Processor};
use crate::component::segmentor::Segmentor;
use crate::component::translator::Translator;
use crate::context::Context;
use crate::key::KeyEvent;
use crate::session::{CommitEntry, Session};

/// Ordered chains of processors, segmentors, and translators.
///
/// Processors run first (first to accept wins), then segmentors split the
/// composing buffer, and finally translators produce candidates.
pub struct Pipeline {
    /// Registered processors, executed in registration order.
    pub processors: Vec<Box<dyn Processor>>,
    /// Registered segmentors, executed in registration order.
    pub segmentors: Vec<Box<dyn Segmentor>>,
    /// Registered translators, executed in registration order.
    pub translators: Vec<Box<dyn Translator>>,
}

impl Pipeline {
    /// Create an empty pipeline with no components registered.
    pub fn new() -> Self {
        Self {
            processors: Vec::new(),
            segmentors: Vec::new(),
            translators: Vec::new(),
        }
    }

    /// Append a processor to the processor chain.
    pub fn register_processor(&mut self, p: Box<dyn Processor>) {
        self.processors.push(p);
    }

    /// Append a segmentor to the segmentor chain.
    pub fn register_segmentor(&mut self, s: Box<dyn Segmentor>) {
        self.segmentors.push(s);
    }

    /// Append a translator to the translator chain.
    pub fn register_translator(&mut self, t: Box<dyn Translator>) {
        self.translators.push(t);
    }

    /// Run the processor chain on a key event.
    ///
    /// The first processor that returns something other than
    /// [`ProcessResult::PassThrough`] wins; remaining processors are skipped.
    pub fn process_key(
        &self,
        ctx: &Context,
        key: &KeyEvent,
        session: &mut Session,
    ) -> ProcessResult {
        for processor in &self.processors {
            let result = processor.process(ctx, key, session);
            if result != ProcessResult::PassThrough {
                return result;
            }
        }
        ProcessResult::PassThrough
    }

    /// Run all segmentors and aggregate their results.
    pub fn segment(&self, ctx: &Context, session: &Session) -> Vec<Segment> {
        let mut all_segments = Vec::new();
        for segmentor in &self.segmentors {
            let segments = segmentor.segment(ctx, session);
            all_segments.extend(segments);
        }
        all_segments
    }

    /// Feed a committed entry to all translators for user dictionary learning.
    pub fn learn(&mut self, entry: &CommitEntry) {
        for translator in &mut self.translators {
            translator.learn(entry);
        }
    }

    /// Run all translators on every segment and aggregate the candidates.
    ///
    /// Returns a vector of `(segment, candidates)` pairs, one per segment.
    pub fn translate(&self, ctx: &Context, segments: &[Segment]) -> Vec<(Segment, Vec<Candidate>)> {
        let mut results = Vec::new();
        for segment in segments {
            let mut candidates = Vec::new();
            for translator in &self.translators {
                let translated = translator.translate(ctx, segment);
                candidates.extend(translated);
            }
            results.push((segment.clone(), candidates));
        }
        results
    }
}

impl Default for Pipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Debug for Pipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pipeline")
            .field("processors", &self.processors.len())
            .field("segmentors", &self.segmentors.len())
            .field("translators", &self.translators.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::ascii_composer::AsciiComposer;
    use crate::component::key_binder::KeyBinder;
    use crate::context::Context;
    use crate::key::KeyEvent;
    use crate::schema::{EngineConfig, Schema, SchemaMeta};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn dummy_schema() -> Schema {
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

    fn dummy_ctx() -> Context {
        Context::new(dummy_schema(), PathBuf::from("/tmp"))
    }

    #[test]
    fn test_pipeline_new() {
        let p = Pipeline::new();
        assert!(p.processors.is_empty());
        assert!(p.segmentors.is_empty());
        assert!(p.translators.is_empty());
    }

    #[test]
    fn test_pipeline_default() {
        let p = Pipeline::default();
        assert!(p.processors.is_empty());
    }

    #[test]
    fn test_pipeline_register_processor() {
        let mut p = Pipeline::new();
        p.register_processor(Box::new(AsciiComposer::new()));
        assert_eq!(p.processors.len(), 1);
    }

    #[test]
    fn test_pipeline_register_segmentor() {
        let mut p = Pipeline::new();
        p.register_segmentor(Box::new(
            crate::component::pinyin_segmentor::PinyinSegmentor::new(),
        ));
        assert_eq!(p.segmentors.len(), 1);
    }

    #[test]
    fn test_pipeline_register_translator() {
        let mut p = Pipeline::new();
        p.register_translator(Box::new(
            crate::component::pinyin_translator::PinyinTranslator::new(
                &PathBuf::from("/nonexistent"),
                1.0,
            ),
        ));
        assert_eq!(p.translators.len(), 1);
    }

    #[test]
    fn test_pipeline_empty_process_key() {
        let p = Pipeline::new();
        let mut session = Session::new();
        let result = p.process_key(&dummy_ctx(), &KeyEvent::from_char('a'), &mut session);
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_pipeline_process_key_first_wins() {
        let mut p = Pipeline::new();
        let key_binder = KeyBinder::new();
        p.register_processor(Box::new(AsciiComposer::new()));
        p.register_processor(Box::new(key_binder));
        let mut session = Session::new();
        // Space on empty composing should passthrough first (ascii_composer),
        // then key_binder also passes through because composing is empty
        let result = p.process_key(&dummy_ctx(), &KeyEvent::from_char(' '), &mut session);
        assert_eq!(result, ProcessResult::PassThrough);
    }

    #[test]
    fn test_pipeline_empty_segment() {
        let p = Pipeline::new();
        let session = Session::new();
        let segments = p.segment(&dummy_ctx(), &session);
        assert!(segments.is_empty());
    }

    #[test]
    fn test_pipeline_empty_translate() {
        let p = Pipeline::new();
        let segments = vec![Segment {
            start: 0,
            end: 2,
            text: "ni".into(),
        }];
        let results = p.translate(&dummy_ctx(), &segments);
        assert_eq!(results.len(), 1);
        let (seg, candidates) = &results[0];
        assert_eq!(seg.text, "ni");
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_pipeline_learn_no_translators() {
        let mut p = Pipeline::new();
        let entry = CommitEntry {
            text: "你".into(),
            code: "ni".into(),
            timestamp: 0,
        };
        p.learn(&entry);
        // Should not panic
    }

    #[test]
    fn test_pipeline_debug() {
        let p = Pipeline::new();
        let debug = format!("{:?}", p);
        assert!(debug.contains("Pipeline"));
        assert!(debug.contains("processors: 0"));
    }
}
