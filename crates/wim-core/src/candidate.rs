//! Candidate and segment types for the IME output.
//!
//! [`Candidate`] represents a possible conversion result with quality ranking.
//! [`Segment`] represents a contiguous span of the composing buffer.
//! [`sort_candidates`] orders candidates by quality (descending) with user
//! entries prioritized at equal quality.

/// A single conversion candidate produced by a translator.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// The candidate text (e.g. "你").
    pub text: String,
    /// Optional annotation (e.g. pinyin code "ni").
    pub comment: Option<String>,
    /// Quality score used for ranking (higher = better).
    pub quality: f64,
    /// Whether this entry comes from the user dictionary.
    pub is_user: bool,
}

impl Candidate {
    /// Create a new candidate with the given text and default values
    /// (no comment, quality 0.0, non-user).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            comment: None,
            quality: 0.0,
            is_user: false,
        }
    }
}

/// A contiguous span of the composing buffer produced by a segmentor.
#[derive(Debug, Clone)]
pub struct Segment {
    /// Start byte offset within the composing buffer.
    pub start: usize,
    /// End byte offset (exclusive).
    pub end: usize,
    /// The substring represented by this segment.
    pub text: String,
}

/// Sort candidates by quality (descending), with user entries first at
/// equal quality.
///
/// NaN quality values are treated as equal to everything (original order
/// preserved relative to other NaNs).
pub fn sort_candidates(candidates: &mut [Candidate]) {
    candidates.sort_by(|a, b| {
        b.quality
            .partial_cmp(&a.quality)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                if a.is_user != b.is_user {
                    if a.is_user {
                        std::cmp::Ordering::Less
                    } else {
                        std::cmp::Ordering::Greater
                    }
                } else {
                    std::cmp::Ordering::Equal
                }
            })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_candidate_new() {
        let c = Candidate::new("test");
        assert_eq!(c.text, "test");
        assert!(c.comment.is_none());
        assert_eq!(c.quality, 0.0);
        assert!(!c.is_user);
    }

    #[test]
    fn test_sort_candidates_by_quality() {
        let mut candidates = vec![
            Candidate {
                text: "low".into(),
                comment: None,
                quality: 1.0,
                is_user: false,
            },
            Candidate {
                text: "high".into(),
                comment: None,
                quality: 10.0,
                is_user: false,
            },
            Candidate {
                text: "mid".into(),
                comment: None,
                quality: 5.0,
                is_user: false,
            },
        ];
        sort_candidates(&mut candidates);
        assert_eq!(candidates[0].text, "high");
        assert_eq!(candidates[1].text, "mid");
        assert_eq!(candidates[2].text, "low");
    }

    #[test]
    fn test_sort_candidates_user_priority() {
        let mut candidates = vec![
            Candidate {
                text: "non_user".into(),
                comment: None,
                quality: 5.0,
                is_user: false,
            },
            Candidate {
                text: "user".into(),
                comment: None,
                quality: 5.0,
                is_user: true,
            },
        ];
        sort_candidates(&mut candidates);
        assert!(candidates[0].is_user);
        assert_eq!(candidates[0].text, "user");
    }

    #[test]
    fn test_sort_candidates_quality_over_user() {
        let mut candidates = vec![
            Candidate {
                text: "user_low".into(),
                comment: None,
                quality: 1.0,
                is_user: true,
            },
            Candidate {
                text: "dict_high".into(),
                comment: None,
                quality: 10.0,
                is_user: false,
            },
        ];
        sort_candidates(&mut candidates);
        assert_eq!(candidates[0].text, "dict_high");
    }

    #[test]
    fn test_sort_candidates_empty() {
        let mut candidates: Vec<Candidate> = vec![];
        sort_candidates(&mut candidates);
        assert!(candidates.is_empty());
    }

    #[test]
    fn test_sort_candidates_same_quality() {
        let mut candidates = vec![
            Candidate {
                text: "a".into(),
                comment: None,
                quality: 1.0,
                is_user: false,
            },
            Candidate {
                text: "b".into(),
                comment: None,
                quality: 1.0,
                is_user: true,
            },
            Candidate {
                text: "c".into(),
                comment: None,
                quality: 1.0,
                is_user: false,
            },
        ];
        sort_candidates(&mut candidates);
        assert!(candidates[0].is_user);
    }

    #[test]
    fn test_sort_candidates_nan_quality() {
        let mut candidates = vec![
            Candidate {
                text: "nan".into(),
                comment: None,
                quality: f64::NAN,
                is_user: false,
            },
            Candidate {
                text: "normal".into(),
                comment: None,
                quality: 1.0,
                is_user: false,
            },
        ];
        sort_candidates(&mut candidates);
        // NaN partial_cmp returns None -> Equal, so original order is preserved
        assert_eq!(candidates[0].text, "nan");
    }
}
