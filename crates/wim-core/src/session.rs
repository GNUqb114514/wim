//! Composing session state.
//!
//! [`Session`] tracks the current composing buffer, cursor position,
//! candidate list, selection, paging, and commit history.
//! [`CommitEntry`] records each committed text along with its source code.

use crate::candidate::Candidate;

/// A snapshot of the session state, returned to the frontend for display.
#[derive(Debug, Clone)]
pub struct SessionStatus {
    /// The current composing (pre-edit) buffer text.
    pub composing: String,
    /// Cursor position within the composing buffer (in bytes).
    pub cursor: usize,
    /// Candidate list for the current composing buffer.
    pub candidates: Vec<Candidate>,
    /// Index of the currently highlighted candidate.
    pub selected: usize,
    /// Current page number in the candidate list.
    pub page: usize,
    /// Number of candidates displayed per page.
    pub page_size: usize,
}

/// A single committed entry, stored for user dictionary learning.
#[derive(Debug, Clone)]
pub struct CommitEntry {
    /// The committed text (e.g. "你好").
    pub text: String,
    /// The source code that produced this text (e.g. "nihao").
    pub code: String,
    /// Unix timestamp of the commit (currently unused, always 0).
    pub timestamp: u64,
}

/// Mutable composing session state.
///
/// Tracks the composing buffer, candidate list, selection, paging, and
/// commit history for the active input session.
#[derive(Debug, Clone)]
pub struct Session {
    /// Current composing (pre-edit) buffer.
    pub composing: String,
    /// Cursor position within the composing buffer (in bytes).
    pub cursor: usize,
    /// Current candidate list (sorted by quality).
    pub candidates: Vec<Candidate>,
    /// Index of the highlighted candidate.
    pub selected: usize,
    /// Number of candidates displayed per page.
    pub page_size: usize,
    /// Current page number.
    pub page: usize,
    /// Commit history for this session.
    pub history: Vec<CommitEntry>,
}

impl Session {
    /// Create a new, empty session with default page size (5).
    pub fn new() -> Self {
        Self {
            composing: String::new(),
            cursor: 0,
            candidates: Vec::new(),
            selected: 0,
            page_size: 5,
            page: 0,
            history: Vec::new(),
        }
    }

    /// Clear the composing buffer, candidates, and selection.
    pub fn clear(&mut self) {
        self.composing.clear();
        self.cursor = 0;
        self.candidates.clear();
        self.selected = 0;
        self.page = 0;
    }

    /// Commit text and record it in history.
    ///
    /// The current composing buffer is stored as the `code` in the entry.
    /// The session is then cleared.
    pub fn commit(&mut self, text: &str) -> CommitEntry {
        let entry = CommitEntry {
            text: text.to_string(),
            code: self.composing.clone(),
            timestamp: 0,
        };
        self.history.push(entry.clone());
        self.clear();
        entry
    }

    /// Return a snapshot of the current session status.
    pub fn status(&self) -> SessionStatus {
        SessionStatus {
            composing: self.composing.clone(),
            cursor: self.cursor,
            candidates: self.candidates.clone(),
            selected: self.selected,
            page: self.page,
            page_size: self.page_size,
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_new() {
        let s = Session::new();
        assert!(s.composing.is_empty());
        assert_eq!(s.cursor, 0);
        assert!(s.candidates.is_empty());
        assert_eq!(s.selected, 0);
        assert_eq!(s.page_size, 5);
        assert_eq!(s.page, 0);
        assert!(s.history.is_empty());
    }

    #[test]
    fn test_session_default() {
        let s = Session::default();
        assert!(s.composing.is_empty());
        assert_eq!(s.page_size, 5);
    }

    #[test]
    fn test_session_clear() {
        let mut s = Session::new();
        s.composing = "test".into();
        s.cursor = 4;
        s.candidates.push(Candidate::new("a"));
        s.selected = 1;
        s.page = 2;
        s.clear();
        assert!(s.composing.is_empty());
        assert_eq!(s.cursor, 0);
        assert!(s.candidates.is_empty());
        assert_eq!(s.selected, 0);
        assert_eq!(s.page, 0);
    }

    #[test]
    fn test_session_clear_empty() {
        let mut s = Session::new();
        s.clear();
        assert!(s.composing.is_empty());
    }

    #[test]
    fn test_session_commit() {
        let mut s = Session::new();
        s.composing = "ni".into();
        let entry = s.commit("你");
        assert_eq!(entry.text, "你");
        assert_eq!(entry.code, "ni");
        assert_eq!(entry.timestamp, 0);
        assert!(s.composing.is_empty());
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.history[0].text, "你");
    }

    #[test]
    fn test_session_commit_empty_text() {
        let mut s = Session::new();
        s.composing = "abc".into();
        let entry = s.commit("");
        assert_eq!(entry.text, "");
        assert_eq!(entry.code, "abc");
    }

    #[test]
    fn test_session_commit_multiple() {
        let mut s = Session::new();
        s.composing = "ni".into();
        s.commit("你");
        s.composing = "hao".into();
        s.commit("好");
        assert_eq!(s.history.len(), 2);
        assert_eq!(s.history[0].text, "你");
        assert_eq!(s.history[1].text, "好");
    }

    #[test]
    fn test_session_status() {
        let mut s = Session::new();
        s.composing = "ni".into();
        s.cursor = 2;
        s.candidates.push(Candidate::new("你"));
        s.selected = 0;
        let status = s.status();
        assert_eq!(status.composing, "ni");
        assert_eq!(status.cursor, 2);
        assert_eq!(status.candidates.len(), 1);
        assert_eq!(status.selected, 0);
        assert_eq!(status.page_size, 5);
        assert_eq!(status.page, 0);
    }

    #[test]
    fn test_session_status_after_clear() {
        let mut s = Session::new();
        s.composing = "test".into();
        s.commit("t");
        let status = s.status();
        assert!(status.composing.is_empty());
        assert_eq!(status.candidates.len(), 0);
    }
}
