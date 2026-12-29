//! Event types and the retry rule.

pub(crate) const MAX_ATTEMPTS: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    LearningSessionCompleted,
    AssessmentCompleted,
}

impl Kind {
    /// The stored name of the type.
    pub fn name(self) -> &'static str {
        match self {
            Self::LearningSessionCompleted => "LearningSessionCompleted",
            Self::AssessmentCompleted => "AssessmentCompleted",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [Self::LearningSessionCompleted, Self::AssessmentCompleted]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// Seconds to wait after a failed attempt, given the number of attempts before it.
pub(crate) fn retry_wait(earlier_attempts: i64) -> i64 {
    match earlier_attempts {
        ..=0 => 10,
        1 => 60,
        2 => 300,
        _ => 1800,
    }
}
