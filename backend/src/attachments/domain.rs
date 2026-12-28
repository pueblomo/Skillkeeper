//! The supported file types. HTML and SVG are left out on purpose: they can run scripts.

/// How many of a file's first bytes `matches` needs.
pub(super) const HEAD_BYTES: usize = 12;

/// Extension and media type.
const TYPES: [(&str, &str); 14] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("pdf", "application/pdf"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("txt", "text/plain"),
    ("md", "text/markdown"),
];

pub(crate) fn extensions() -> Vec<&'static str> {
    TYPES.iter().map(|(extension, _)| *extension).collect()
}

/// The type the name's extension stands for, if it is supported.
pub(super) fn media_type(name: &str) -> Option<&'static str> {
    let (_, extension) = name.rsplit_once('.')?;
    TYPES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(extension))
        .map(|(_, media_type)| *media_type)
}

/// Whether a file of this type can start with `head`. Any start fits a text: see `valid_part`.
pub(super) fn matches(media_type: &str, head: &[u8]) -> bool {
    let at = |offset: usize, expected: &[u8]| {
        head.get(offset..)
            .is_some_and(|rest| rest.starts_with(expected))
    };
    match media_type {
        "image/png" => at(0, b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => at(0, b"\xff\xd8\xff"),
        "image/gif" => at(0, b"GIF8"),
        "image/webp" => at(0, b"RIFF") && at(8, b"WEBP"),
        "application/pdf" => at(0, b"%PDF-"),
        "audio/mpeg" => at(0, b"ID3") || matches!(head, [0xff, second, ..] if *second >= 0xe0),
        "audio/mp4" | "video/mp4" => at(4, b"ftyp"),
        "audio/wav" => at(0, b"RIFF") && at(8, b"WAVE"),
        "audio/ogg" => at(0, b"OggS"),
        "video/webm" => at(0, b"\x1a\x45\xdf\xa3"),
        _ => media_type.starts_with("text/"),
    }
}

/// `false` for a text with a NUL byte. To be asked for every part of a file.
pub(super) fn valid_part(media_type: &str, part: &[u8]) -> bool {
    !media_type.starts_with("text/") || !part.contains(&0)
}

#[cfg(test)]
mod tests {
    use super::{HEAD_BYTES, TYPES, extensions, matches, media_type, valid_part};

    #[test]
    fn the_last_extension_decides_in_any_case() {
        for (extension, expected) in TYPES {
            assert_eq!(media_type(&format!("a.b.{extension}")), Some(expected));
            let upper = extension.to_uppercase();
            assert_eq!(media_type(&format!("a.{upper}")), Some(expected));
        }
        for name in ["png", "a", "a.", "a.svg", "a.html", "a.png.exe", "a.png "] {
            assert_eq!(media_type(name), None, "{name}");
        }
        assert_eq!(extensions().len(), TYPES.len());
    }

    #[test]
    fn content_must_start_as_its_type_does() {
        let heads: [(&str, &[u8]); 13] = [
            ("image/png", b"\x89PNG\r\n\x1a\n"),
            ("image/jpeg", b"\xff\xd8\xff"),
            ("image/gif", b"GIF8"),
            ("image/webp", b"RIFF....WEBP"),
            ("application/pdf", b"%PDF-"),
            ("audio/mpeg", b"ID3"),
            ("audio/mpeg", b"\xff\xe0"),
            ("audio/mp4", b"....ftyp"),
            ("audio/wav", b"RIFF....WAVE"),
            ("audio/ogg", b"OggS"),
            ("video/mp4", b"....ftyp"),
            ("video/webm", b"\x1a\x45\xdf\xa3"),
            ("text/plain", b"x"),
        ];
        for (media_type, head) in heads {
            assert!(head.len() <= HEAD_BYTES, "{media_type}");
            assert!(matches(media_type, head), "{media_type}");
            if media_type != "text/plain" {
                assert!(
                    !matches(media_type, &head[..head.len() - 1]),
                    "{media_type}"
                );
                assert!(!matches(media_type, b"something else"), "{media_type}");
            }
        }
        assert!(!matches("audio/mpeg", b"\xff\x1f"));
        assert!(!matches("text", b"x"));
    }

    #[test]
    fn only_texts_may_not_have_a_nul_byte() {
        assert!(!valid_part("text/plain", b"a\0"));
        assert!(!valid_part("text/markdown", b"\0"));
        assert!(valid_part("text/plain", "ü".as_bytes()));
        assert!(valid_part("image/png", b"\0"));
    }
}
