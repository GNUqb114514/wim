//! Component system for the IME processing pipeline.
//!
//! This module defines the [`Component`] base trait and three derived traits:
//! - [`Processor`](processor::Processor) — handles key events
//! - [`Segmentor`](segmentor::Segmentor) — splits composing text into segments
//! - [`Translator`](translator::Translator) — looks up candidates for segments
//!
//! Built-in implementations:
//! - [`AsciiComposer`](ascii_composer::AsciiComposer) — Chinese/English mode toggle
//! - [`KeyBinder`](key_binder::KeyBinder) — Space/Enter/Backspace/Escape/Number handling
//! - [`PinyinSegmentor`](pinyin_segmentor::PinyinSegmentor) — pinyin syllable segmentation
//! - [`PinyinTranslator`](pinyin_translator::PinyinTranslator) — pinyin → candidate lookup

pub mod ascii_composer;
pub mod echo_composer;
pub mod key_binder;
pub mod pinyin_segmentor;
pub mod pinyin_translator;
pub mod processor;
pub mod segmentor;
pub mod translator;

use std::fmt::Debug;

/// Base trait for all pipeline components.
///
/// All components must be [`Debug`], [`Send`], and [`Sync`]. The `name`
/// method returns a string identifier matching the component name used
/// in schema configuration (e.g. `"ascii_composer"`).
pub trait Component: Debug + Send + Sync {
    /// Return the component's name string as used in schema TOML files.
    fn name(&self) -> &'static str;
}
