use serde::Deserialize;

const NAME_CHARS: usize = 120;
const TEXT_CHARS: usize = 2000;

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

/// The trimmed name, if it is 1–120 characters without control characters.
pub fn name(input: &str) -> Option<&str> {
    let name = input.trim();
    let fits = (1..=NAME_CHARS).contains(&name.chars().count());
    (fits && !name.chars().any(char::is_control)).then_some(name)
}

pub fn valid_text(text: &str) -> bool {
    text.chars().count() <= TEXT_CHARS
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
    use super::{list_filter, name, valid_text};

    #[test]
    fn limits_count_characters() {
        assert_eq!(name("  é  "), Some("é"));
        assert!(name(&"é".repeat(120)).is_some());
        assert_eq!(name(&"é".repeat(121)), None);
        assert_eq!(name(" "), None);
        assert_eq!(name("a\tb"), None);
        assert!(valid_text(&"é".repeat(2000)));
        assert!(!valid_text(&"é".repeat(2001)));
    }

    #[test]
    fn only_known_list_queries_pass() {
        assert_eq!(list_filter(None), Some("ACTIVE"));
        assert_eq!(list_filter(Some("status=ALL")), Some("ALL"));
        assert_eq!(list_filter(Some("")), None);
        assert_eq!(list_filter(Some("status=ALL&x=1")), None);
    }
}
