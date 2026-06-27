//! [`Translator`] trait for looking up candidates from segments.
//!
//! Translators run in the third stage of the pipeline. Each translator
//! independently produces candidates for a given segment; results are
//! aggregated and sorted by quality.
//!
//! The optional [`learn`](Translator::learn) method allows translators
//! to record committed entries for user dictionary learning.

use super::Component;
use crate::candidate::{Candidate, Segment};
use crate::context::Context;
use crate::session::CommitEntry;

/// A pipeline component that produces candidates for a given segment.
///
/// Translators run after segmentors. Each translator independently produces
/// a list of [`Candidate`]s for each segment; results are aggregated and
/// sorted by quality.
///
/// The optional [`learn`](Translator::learn) method allows the translator
/// to record committed entries for user dictionary learning.
pub trait Translator: Component {
    /// Look up candidates for a single segment.
    fn translate(&self, ctx: &Context, segment: &Segment) -> Vec<Candidate>;

    /// Optionally learn from a committed entry (default: no-op).
    fn learn(&mut self, _entry: &CommitEntry) {}
}
