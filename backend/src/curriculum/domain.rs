use crate::text;
use serde::Deserialize;

pub const MAX_CRITERIA: usize = 40;
const CRITERION_CHARS: usize = 300;

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Normal => "NORMAL",
            Self::High => "HIGH",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Active,
    Paused,
    Archived,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Paused => "PAUSED",
            Self::Archived => "ARCHIVED",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CompetencyType {
    Knowledge,
    Practical,
    Mixed,
}

impl CompetencyType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Knowledge => "KNOWLEDGE",
            Self::Practical => "PRACTICAL",
            Self::Mixed => "MIXED",
        }
    }
}

/// What a prerequisite can recommend. Retention comes from review history, so it is no choice here.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Dimension {
    Understanding,
    Application,
}

impl Dimension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Understanding => "UNDERSTANDING",
            Self::Application => "APPLICATION",
        }
    }
}

/// A level only means something together with a dimension.
pub fn valid_recommendation(dimension: Option<Dimension>, level: Option<i64>) -> bool {
    level.is_none_or(|level| dimension.is_some() && (1..=5).contains(&level))
}

/// The trimmed text of a rubric criterion, if text and level are allowed.
pub fn criterion(level: i64, description: &str) -> Option<&str> {
    let description = text::line(description, CRITERION_CHARS)?;
    (1..=5).contains(&level).then_some(description)
}

/// The graph revision a remove is based on. `None` for any query but `revision=<integer>`.
pub fn graph_revision(query: Option<&str>) -> Option<i64> {
    query?.strip_prefix("revision=")?.parse().ok()
}

/// The status a list query asks for, or `ALL`. `None` for any other query.
pub fn list_filter(query: Option<&str>) -> Option<&'static str> {
    match query {
        None | Some("status=ACTIVE") => Some("ACTIVE"),
        Some("status=PAUSED") => Some("PAUSED"),
        Some("status=ARCHIVED") => Some("ARCHIVED"),
        Some("status=ALL") => Some("ALL"),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Dimension, criterion, graph_revision, list_filter, valid_recommendation};

    #[test]
    fn only_known_list_queries_pass() {
        assert_eq!(list_filter(None), Some("ACTIVE"));
        assert_eq!(list_filter(Some("status=ALL")), Some("ALL"));
        assert_eq!(list_filter(Some("")), None);
        assert_eq!(list_filter(Some("status=ALL&x=1")), None);
    }

    #[test]
    fn a_level_needs_a_dimension_and_is_one_to_five() {
        let dimension = Some(Dimension::Application);
        assert!(valid_recommendation(None, None));
        assert!(valid_recommendation(dimension, None));
        assert!(valid_recommendation(dimension, Some(1)));
        assert!(valid_recommendation(dimension, Some(5)));
        assert!(!valid_recommendation(dimension, Some(0)));
        assert!(!valid_recommendation(dimension, Some(6)));
        assert!(!valid_recommendation(None, Some(3)));
    }

    #[test]
    fn a_criterion_has_a_level_and_one_line_of_text() {
        assert_eq!(criterion(1, "  Explain it "), Some("Explain it"));
        assert!(criterion(5, &"é".repeat(300)).is_some());
        assert_eq!(criterion(5, &"é".repeat(301)), None);
        assert_eq!(criterion(0, "Explain it"), None);
        assert_eq!(criterion(6, "Explain it"), None);
        assert_eq!(criterion(1, " "), None);
        assert_eq!(criterion(1, "two\nlines"), None);
    }

    #[test]
    fn only_a_single_integer_revision_passes() {
        assert_eq!(graph_revision(Some("revision=12")), Some(12));
        for query in [
            "",
            "revision",
            "revision=",
            "revision=1.0",
            "revision=1&x=1",
            "x=1",
        ] {
            assert_eq!(graph_revision(Some(query)), None, "{query}");
        }
        assert_eq!(graph_revision(None), None);
    }
}
