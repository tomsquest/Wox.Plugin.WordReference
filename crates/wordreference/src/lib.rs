//! Build WordReference request parameters and parse its dictionary pages.
//!
//! The crate has no HTTP client of its own: the Wox plugin fetches through the
//! sandboxed `HttpFetch` API and the canary binary uses `ureq`. Both must send
//! [`COOKIE_HEADER`], or WordReference answers HTTP 418 with a JavaScript challenge.

use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;

mod dictionaries;
pub use dictionaries::{Dictionary, DICTIONARIES};

pub const BASE_URL: &str = "https://www.wordreference.com";

/// WordReference serves a JavaScript cookie challenge (HTTP 418) to clients
/// without this cookie. Sending it up front returns the dictionary page.
pub const COOKIE_HEADER: (&str, &str) = ("Cookie", "nginx_wr_human=1");

/// URL of the dictionary page for `word` in dictionary `dict` (for example `enfr`).
pub fn translation_url(dict: &str, word: &str) -> String {
    format!("{BASE_URL}/{dict}/{}", percent_encode(word.trim()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// English section title from the `title` attribute, e.g. "Principal Translations".
    pub title: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Headword as written in the source language, e.g. "cat".
    pub source: String,
    /// Part of speech of the headword, e.g. "n".
    pub source_pos: Option<String>,
    /// Source-language gloss, e.g. "feline: domestic".
    pub context: Option<String>,
    /// Target-language gloss, e.g. "animal domestique".
    pub sense: Option<String>,
    pub translations: Vec<Translation>,
    pub source_example: Option<String>,
    pub target_examples: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    pub pos: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// The word has at least one dictionary entry.
    Found(Vec<Section>),
    /// WordReference has no entry for the word (it answers HTTP 404 with a message).
    NotFound,
    /// The page has neither entries nor a "no translation" message: the layout or
    /// the anti-bot protection has probably changed.
    Unrecognized,
}

/// A CSS selector parsed once, on first use.
macro_rules! selector {
    ($css:literal) => {{
        static SELECTOR: LazyLock<Selector> =
            LazyLock::new(|| Selector::parse($css).expect("static selector"));
        &*SELECTOR
    }};
}

/// Parse a WordReference dictionary page.
pub fn parse(html: &str) -> Page {
    let doc = Html::parse_document(html);
    let sections = parse_sections(&doc);
    if !sections.is_empty() {
        return Page::Found(sections);
    }
    if doc.select(selector!("#noEntryFound")).next().is_some() {
        return Page::NotFound;
    }
    Page::Unrecognized
}

fn parse_sections(doc: &Html) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for table in doc.select(selector!("table.WRD")) {
        let title = table
            .select(selector!("tr.wrtopsection td[title]"))
            .next()
            .and_then(|td| td.value().attr("title"))
            .unwrap_or_default()
            .to_string();

        // Rows of one entry share the class "even" or "odd"; the class alternates between entries.
        let rows: Vec<ElementRef> = table.select(selector!("tr.even, tr.odd")).collect();
        let entries: Vec<Entry> = rows
            .chunk_by(|a, b| has_class(a.value(), "even") == has_class(b.value(), "even"))
            .filter_map(parse_entry)
            .collect();
        if entries.is_empty() {
            continue;
        }
        match sections.iter_mut().find(|s| s.title == title) {
            Some(section) => section.entries.extend(entries),
            None => sections.push(Section { title, entries }),
        }
    }
    sections
}

fn parse_entry(rows: &[ElementRef]) -> Option<Entry> {
    let head = rows.first()?;
    let from = head.select(selector!("td.FrWrd")).next()?;
    let source = first_text(from, selector!("strong"))?;
    let source_pos = first_text(from, selector!("em.POS2"));

    // The middle cell holds "(context)" and an optional target-language sense span.
    let middle = head.select(selector!(":scope > td")).nth(1);
    let sense = middle.and_then(|td| first_text(td, selector!("span.dsense > span")));
    let context = middle.and_then(|td| nonempty(clean(parenthesized(&context_text(td))?)));

    let mut translations = Vec::new();
    let mut source_example = None;
    let mut target_examples = Vec::new();
    for row in rows {
        if let Some(to) = row.select(selector!("td.ToWrd")).next() {
            if let Some(text) = nonempty(translation_text(to)) {
                let pos = first_text(to, selector!("em.POS2"));
                translations.push(Translation { text, pos });
            }
        }
        if source_example.is_none() {
            source_example = first_text(*row, selector!("td.FrEx"));
        }
        target_examples.extend(first_text(*row, selector!("td.ToEx")));
    }
    if translations.is_empty() {
        return None;
    }
    Some(Entry {
        source,
        source_pos,
        context,
        sense,
        translations,
        source_example,
        target_examples,
    })
}

/// Text of the middle cell without the target-language sense (`span.dsense`) and the
/// register labels (`i.Fr2`, e.g. "informal"). Placeholders such as `[sb]` are kept.
fn context_text(td: ElementRef) -> String {
    let mut out = String::new();
    for child in td.children() {
        if let Some(text) = child.value().as_text() {
            out.push_str(text);
        } else if let Some(el) = ElementRef::wrap(child) {
            let e = el.value();
            if !has_class(e, "dsense") && !has_class(e, "Fr2") {
                out.extend(el.text());
            }
        }
    }
    out
}

/// Content of the first parenthesized group, nested parentheses included.
fn parenthesized(s: &str) -> Option<&str> {
    let start = s.find('(')? + 1;
    let mut depth = 1;
    for (i, c) in s[start..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[start..start + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Visible text of a translation cell. Skipped: the part of speech, the hover
/// labels ("SC", "H"...), and everything after the first line break, where
/// Chinese repeats the word in traditional script and Japanese adds its reading.
fn translation_text(cell: ElementRef) -> String {
    let mut out = String::new();
    push_first_line(cell, &mut out);
    clean(&out)
}

/// Append the visible text of `el` up to the first `<br>`; false once it is reached.
fn push_first_line(el: ElementRef, out: &mut String) -> bool {
    for child in el.children() {
        if let Some(text) = child.value().as_text() {
            out.push_str(text);
        } else if let Some(child) = ElementRef::wrap(child) {
            let e = child.value();
            if e.name() == "br" {
                return false;
            }
            let hidden = (e.name() == "em" && has_class(e, "POS2")) || has_class(e, "tooltip");
            if !hidden && !push_first_line(child, out) {
                return false;
            }
        }
    }
    true
}

fn has_class(e: &scraper::node::Element, class: &str) -> bool {
    e.has_class(class, scraper::CaseSensitivity::CaseSensitive)
}

/// Cleaned text of the first element matching `selector` under `el`, if not empty.
fn first_text(el: ElementRef, selector: &Selector) -> Option<String> {
    nonempty(clean(
        &el.select(selector).next()?.text().collect::<String>(),
    ))
}

fn nonempty(s: String) -> Option<String> {
    Some(s).filter(|s| !s.is_empty())
}

/// Collapse whitespace (including &nbsp;) and drop WordReference's "⇒" phrasal-verb marker.
fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s
        .split(|c: char| c.is_whitespace() || c == '⇒')
        .filter(|w| !w.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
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

    #[test]
    fn parenthesized_keeps_nested_groups() {
        assert_eq!(parenthesized(" (a (US) b) (c)"), Some("a (US) b"));
        assert_eq!(parenthesized("(open"), None);
        assert_eq!(parenthesized("none"), None);
    }

    #[test]
    fn clean_collapses_whitespace_and_arrows() {
        assert_eq!(clean("  look\u{a0}up⇒ \n"), "look up");
    }
}
