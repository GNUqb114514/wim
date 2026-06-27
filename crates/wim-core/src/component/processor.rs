//! [`Processor`] trait and [`ProcessResult`] enum.
//!
//! Processors handle key events in the first stage of the pipeline.
//! The first processor that does not return [`PassThrough`](ProcessResult::PassThrough)
//! wins; subsequent processors are not called.

use super::Component;
use crate::context::Context;
use crate::key::KeyEvent;
use crate::session::Session;

/// The result of [`Processor::process`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessResult {
    /// Key was consumed by this processor. Continue with segment /
    /// translate if the composing buffer is non-empty.
    Accepted,
    /// Key was not handled; pass to the next processor in the chain.
    PassThrough,
    /// Commit `text` immediately and clear the session.
    Commit(String),
    /// Clear the composing state without committing.
    Clear,
}

/// A pipeline component that handles key events.
///
/// Processors run first in the pipeline. The first processor that does not
/// return [`PassThrough`](ProcessResult::PassThrough) wins; subsequent
/// processors are skipped.
pub trait Processor: Component {
    /// Process a key event and optionally mutate the session.
    fn process(&self, ctx: &Context, key: &KeyEvent, session: &mut Session) -> ProcessResult;
}
