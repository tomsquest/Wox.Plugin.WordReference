//! Build WordReference request parameters and parse its dictionary pages.
//!
//! The crate has no HTTP client of its own: the Wox plugin fetches through the
//! sandboxed `HttpFetch` API. Every request must send [`COOKIE_HEADER`], or
//! WordReference answers HTTP 418 with a JavaScript challenge.

pub const BASE_URL: &str = "https://www.wordreference.com";

/// WordReference serves a JavaScript cookie challenge (HTTP 418) to clients
/// without this cookie. Sending it up front returns the dictionary page.
pub const COOKIE_HEADER: (&str, &str) = ("Cookie", "nginx_wr_human=1");

/// URL of the dictionary page for `word` in dictionary `dict` (for example `enfr`).
pub fn translation_url(dict: &str, word: &str) -> String {
    format!("{BASE_URL}/{dict}/{}", percent_encode(word.trim()))
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_spaces_and_accents() {
        assert_eq!(
            translation_url("fren", " pomme de terre "),
            "https://www.wordreference.com/fren/pomme%20de%20terre"
        );
        assert_eq!(
            translation_url("fren", "été"),
            "https://www.wordreference.com/fren/%C3%A9t%C3%A9"
        );
    }
}
