use serde::Deserialize;
use std::collections::HashSet;

/// One day.
const MAX_MINUTES: i64 = 1440;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Mode {
    Learn,
    Practice,
    Review,
    Apply,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Learn => "LEARN",
            Self::Practice => "PRACTICE",
            Self::Review => "REVIEW",
            Self::Apply => "APPLY",
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Difficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "EASY",
            Self::Medium => "MEDIUM",
            Self::Hard => "HARD",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Active,
    Archived,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Archived => "ARCHIVED",
        }
    }
}

/// How a completed session went.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Outcome {
    Struggled,
    MostlyWorked,
    Confident,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Struggled => "STRUGGLED",
            Self::MostlyWorked => "MOSTLY_WORKED",
            Self::Confident => "CONFIDENT",
        }
    }
}

pub fn valid_duration(minutes: i64) -> bool {
    (1..=MAX_MINUTES).contains(&minutes)
}

/// Whether no id appears twice.
pub fn distinct(ids: &[String]) -> bool {
    let mut seen = HashSet::new();
    ids.iter().all(|id| seen.insert(id))
}

/// The status a list query asks for, or `ALL`. `None` for any other query.
pub fn list_filter(query: Option<&str>) -> Option<&'static str> {
    match query {
        None | Some("status=ACTIVE") => Some("ACTIVE"),
        Some("status=ARCHIVED") => Some("ARCHIVED"),
        Some("status=ALL") => Some("ALL"),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{distinct, list_filter, valid_duration};

    #[test]
    fn a_duration_is_one_minute_to_one_day() {
        for (minutes, valid) in [
            (-1, false),
            (0, false),
            (1, true),
            (1440, true),
            (1441, false),
        ] {
            assert_eq!(valid_duration(minutes), valid, "{minutes}");
        }
    }

    #[test]
    fn repeated_ids_are_found_anywhere() {
        let ids = |list: &[&str]| list.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        assert!(distinct(&[]));
        assert!(distinct(&ids(&["a", "b", "c"])));
        assert!(!distinct(&ids(&["a", "b", "a"])));
    }

    #[test]
    fn only_known_list_queries_pass() {
        assert_eq!(list_filter(None), Some("ACTIVE"));
        assert_eq!(list_filter(Some("status=ARCHIVED")), Some("ARCHIVED"));
        assert_eq!(list_filter(Some("status=ALL")), Some("ALL"));
        assert_eq!(list_filter(Some("status=PAUSED")), None);
        assert_eq!(list_filter(Some("")), None);
    }
}
