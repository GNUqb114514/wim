//! [`Segmentor`] trait for splitting composing text into segments.
//!
//! Segmentors run in the second stage of the pipeline, after processors
//! have updated the composing buffer. Each segmentor independently produces
//! a list of [`Segment`]s; results are aggregated.

use super::Component;
use crate::candidate::Segment;
use crate::context::Context;
use crate::session::Session;

/// A pipeline component that splits the composing buffer into segments.
///
/// Segmentors run after processors have updated the composing buffer.
/// Each segmentor independently produces a list of [`Segment`]s; results
/// from all segmentors are aggregated.
pub trait Segmentor: Component {
    /// Segment the current composing text.
    fn segment(&self, ctx: &Context, session: &Session) -> Vec<Segment>;
}
