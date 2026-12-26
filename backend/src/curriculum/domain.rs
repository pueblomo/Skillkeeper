use serde::Deserialize;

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
    use super::list_filter;

    #[test]
    fn only_known_list_queries_pass() {
        assert_eq!(list_filter(None), Some("ACTIVE"));
        assert_eq!(list_filter(Some("status=ALL")), Some("ALL"));
        assert_eq!(list_filter(Some("")), None);
        assert_eq!(list_filter(Some("status=ALL&x=1")), None);
    }
}
