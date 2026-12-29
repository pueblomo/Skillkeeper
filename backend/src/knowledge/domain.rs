//! What a knowledge item may hold.

use crate::text;
use serde::Deserialize;

const URL_CHARS: usize = 2000;
const BOOK_CHARS: usize = 500;
const BODY_CHARS: usize = 10_000;
const TAGS: usize = 20;
const TAG_CHARS: usize = 40;
const TITLE_CHARS: usize = 120;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Kind {
    Link,
    Book,
    Note,
    Question,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Link => "LINK",
            Self::Book => "BOOK",
            Self::Note => "NOTE",
            Self::Question => "QUESTION",
        }
    }

    /// `None` for a value the database cannot hold.
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Link, Self::Book, Self::Note, Self::Question]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Inbox,
    Saved,
    InProgress,
    Completed,
    Archived,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "INBOX",
            Self::Saved => "SAVED",
            Self::InProgress => "IN_PROGRESS",
            Self::Completed => "COMPLETED",
            Self::Archived => "ARCHIVED",
        }
    }
}

/// The title to store: trimmed, or for a link without one the start of its URL.
pub fn title(kind: Kind, title: &str, source: &str) -> Option<String> {
    if kind == Kind::Link && title.trim().is_empty() {
        return Some(source.chars().take(TITLE_CHARS).collect());
    }
    text::name(title).map(str::to_owned)
}

pub fn valid_source(kind: Kind, source: &str) -> bool {
    match kind {
        Kind::Link => valid_url(source),
        Kind::Book => source.chars().count() <= BOOK_CHARS && !source.chars().any(char::is_control),
        Kind::Note | Kind::Question => source.is_empty(),
    }
}

pub fn valid_body(kind: Kind, body: &str) -> bool {
    let required = matches!(kind, Kind::Note | Kind::Question);
    body.chars().count() <= BODY_CHARS && !(required && body.trim().is_empty())
}

/// An `http` or `https` URL with a host, an optional port and no user name.
fn valid_url(url: &str) -> bool {
    if url.chars().count() > URL_CHARS
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return false;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    // An IPv6 host holds colons of its own, inside brackets.
    let (host, port) = if let Some(address) = authority.strip_prefix('[') {
        let Some((host, after)) = address.split_once(']') else {
            return false;
        };
        match after.strip_prefix(':') {
            Some(port) => (host, Some(port)),
            None if after.is_empty() => (host, None),
            None => return false,
        }
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    !host.is_empty()
        && port.is_none_or(|port| {
            port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()
        })
}

/// The trimmed tags, if there are at most 20 of them, each fits and none repeats.
pub fn tags(tags: &[String]) -> Option<Vec<&str>> {
    let mut clean = Vec::new();
    for tag in tags {
        let tag = text::line(tag, TAG_CHARS)?;
        if tag.contains(',') || clean.contains(&tag) {
            return None;
        }
        clean.push(tag);
    }
    (clean.len() <= TAGS).then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::{Kind, tags, title, valid_body, valid_source, valid_url};

    #[test]
    fn only_web_urls_with_a_host_pass() {
        for url in [
            "http://a",
            "HTTPS://a.example:65535/b?c#d@e",
            "http://[::1]:80/",
        ] {
            assert!(valid_url(url), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "ftp://a",
            "http://",
            "http://:80",
            "http://u@a",
            "http://a:+1",
            "http://a:65536",
            "http://[::1",
            "http://[::1]x",
            "http://a b",
        ] {
            assert!(!valid_url(url), "{url}");
        }
    }

    #[test]
    fn source_body_and_title_depend_on_the_kind() {
        assert!(valid_source(Kind::Book, ""));
        assert!(!valid_source(Kind::Book, "a\nb"));
        assert!(!valid_source(Kind::Note, "x"));
        assert!(valid_body(Kind::Link, ""));
        assert!(!valid_body(Kind::Question, " \n"));
        assert_eq!(title(Kind::Link, " ", "http://a"), Some("http://a".into()));
        assert_eq!(title(Kind::Note, " ", ""), None);
    }

    #[test]
    fn tags_are_trimmed_and_distinct() {
        let owned = |values: &[&str]| values.iter().map(|&v| v.to_owned()).collect::<Vec<_>>();
        assert_eq!(tags(&owned(&[" a ", "b"])), Some(vec!["a", "b"]));
        assert_eq!(tags(&owned(&["a", " a"])), None);
        assert_eq!(tags(&owned(&["a,b"])), None);
    }
}
