use std::collections::HashSet;

/// Whether a competency of this type can be assessed in this dimension.
pub fn assessable(kind: &str, dimension: &str) -> bool {
    matches!(
        (kind, dimension),
        ("KNOWLEDGE" | "MIXED", "UNDERSTANDING") | ("PRACTICAL" | "MIXED", "APPLICATION")
    )
}

pub fn valid_level(level: i64) -> bool {
    (0..=5).contains(&level)
}

/// `positions` are the criteria of the assessed dimension.
pub fn valid_met(met: &[i64], positions: &[i64]) -> bool {
    let mut seen = HashSet::new();
    met.iter()
        .all(|position| positions.contains(position) && seen.insert(position))
}

/// The level of the latest assessment of `dimension`, from (dimension, level) pairs, newest first.
/// `None` is unassessed, which is not level 0.
pub fn current<'a>(
    history: impl IntoIterator<Item = (&'a str, i64)>,
    dimension: &str,
) -> Option<i64> {
    history
        .into_iter()
        .find_map(|(assessed, level)| (assessed == dimension).then_some(level))
}

#[cfg(test)]
mod tests {
    use super::{assessable, current, valid_level, valid_met};

    #[test]
    fn the_type_decides_the_dimensions() {
        for (kind, understanding, application) in [
            ("KNOWLEDGE", true, false),
            ("PRACTICAL", false, true),
            ("MIXED", true, true),
        ] {
            assert_eq!(assessable(kind, "UNDERSTANDING"), understanding, "{kind}");
            assert_eq!(assessable(kind, "APPLICATION"), application, "{kind}");
        }
    }

    #[test]
    fn levels_are_zero_to_five() {
        assert!(valid_level(0));
        assert!(valid_level(5));
        assert!(!valid_level(-1));
        assert!(!valid_level(6));
    }

    #[test]
    fn met_criteria_are_distinct_and_known() {
        assert!(valid_met(&[], &[]));
        assert!(valid_met(&[2, 0], &[0, 2]));
        assert!(!valid_met(&[1], &[0, 2]));
        assert!(!valid_met(&[0, 0], &[0, 2]));
    }

    #[test]
    fn the_newest_assessment_counts() {
        let history = [("APPLICATION", 0), ("UNDERSTANDING", 2), ("APPLICATION", 4)];
        assert_eq!(current(history, "APPLICATION"), Some(0));
        assert_eq!(current(history, "UNDERSTANDING"), Some(2));
        assert_eq!(current([], "APPLICATION"), None);
    }
}
