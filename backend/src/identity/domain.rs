use std::time::{Duration, Instant};

pub const SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;
const ATTEMPTS: u32 = 10;
const WINDOW: Duration = Duration::from_secs(60);

/// The trimmed username, if it is acceptable.
pub fn username(input: &str) -> Option<&str> {
    let name = input.trim();
    let valid = (3..=64).contains(&name.chars().count()) && !name.chars().any(char::is_control);
    valid.then_some(name)
}

pub fn valid_password(password: &str) -> bool {
    (12..=128).contains(&password.chars().count())
}

/// Fixed-window attempt limiter.
#[derive(Default)]
pub struct RateWindow {
    started: Option<Instant>,
    used: u32,
}

impl RateWindow {
    pub fn allow(&mut self, now: Instant) -> bool {
        if self
            .started
            .is_none_or(|started| now.duration_since(started) >= WINDOW)
        {
            self.started = Some(now);
            self.used = 0;
        }
        if self.used >= ATTEMPTS {
            return false;
        }
        self.used += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_measured_in_characters_after_trimming() {
        assert_eq!(username("  äöü "), Some("äöü"));
        assert_eq!(username("  ab "), None);
        assert_eq!(username(&"a".repeat(65)), None);
        assert_eq!(username("a\tbc"), None);
        assert!(valid_password(&"ü".repeat(12)));
        assert!(!valid_password(&"p".repeat(11)));
        assert!(!valid_password(&"p".repeat(129)));
    }

    #[test]
    fn the_window_resets_after_a_minute() {
        let mut window = RateWindow::default();
        let start = Instant::now();
        assert!((0..10).all(|_| window.allow(start)));
        assert!(!window.allow(start + Duration::from_secs(59)));
        assert!(window.allow(start + WINDOW));
    }
}
