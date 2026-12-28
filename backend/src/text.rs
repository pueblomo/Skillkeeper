//! Limits for the texts a user types, shared by all modules.

const NAME_CHARS: usize = 120;
const TEXT_CHARS: usize = 2000;

/// The trimmed name, if it is 1–120 characters without control characters.
pub(crate) fn name(input: &str) -> Option<&str> {
    line(input, NAME_CHARS)
}

/// The trimmed text, if it is 1 to `max_chars` characters without control characters.
pub(crate) fn line(input: &str, max_chars: usize) -> Option<&str> {
    let line = input.trim();
    let fits = (1..=max_chars).contains(&line.chars().count());
    (fits && !line.chars().any(char::is_control)).then_some(line)
}

pub(crate) fn valid_text(text: &str) -> bool {
    text.chars().count() <= TEXT_CHARS
}

#[cfg(test)]
mod tests {
    use super::{name, valid_text};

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
}
