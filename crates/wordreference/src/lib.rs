//! Build WordReference request parameters and parse its dictionary pages.
//!
//! The crate has no HTTP client of its own: the Wox plugin fetches through the
//! sandboxed `HttpFetch` API and the canary binary uses `ureq`. Both must send
//! [`COOKIE_HEADER`], or WordReference answers HTTP 418 with a JavaScript challenge.

use scraper::{ElementRef, Html, Selector};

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

/// Parse a WordReference dictionary page.
pub fn parse(html: &str) -> Page {
    let doc = Html::parse_document(html);
    let sections = parse_sections(&doc);
    if !sections.is_empty() {
        return Page::Found(sections);
    }
    if doc.select(&sel("#noEntryFound")).next().is_some() {
        return Page::NotFound;
    }
    Page::Unrecognized
}

fn parse_sections(doc: &Html) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for table in doc.select(&sel("table.WRD")) {
        let title = table
            .select(&sel("tr.wrtopsection td[title]"))
            .next()
            .and_then(|td| td.value().attr("title"))
            .unwrap_or_default()
            .to_string();

        // Rows of one entry share the class "even" or "odd"; the class alternates between entries.
        let mut groups: Vec<Vec<ElementRef>> = Vec::new();
        let mut last_class: Option<&str> = None;
        for row in table.select(&sel("tr.even, tr.odd")) {
            let class = if has_class(row.value(), "even") {
                "even"
            } else {
                "odd"
            };
            if last_class != Some(class) {
                groups.push(Vec::new());
                last_class = Some(class);
            }
            groups.last_mut().unwrap().push(row);
        }
        let entries: Vec<Entry> = groups.iter().filter_map(|rows| parse_entry(rows)).collect();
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
    let from = head.select(&sel("td.FrWrd")).next()?;
    let source = clean(&text_of(from.select(&sel("strong")).next()?));
    if source.is_empty() {
        return None;
    }
    let source_pos = from
        .select(&sel("em.POS2"))
        .next()
        .map(|em| clean(&text_of(em)))
        .filter(|s| !s.is_empty());

    // The middle cell holds "(context)" and an optional target-language sense span.
    let middle = head.select(&sel(":scope > td")).nth(1);
    let sense = middle
        .and_then(|td| td.select(&sel("span.dsense > span")).next())
        .map(|span| clean(&text_of(span)))
        .filter(|s| !s.is_empty());
    let context = middle.and_then(|td| {
        let own: String = td
            .children()
            .filter_map(|n| n.value().as_text().map(|t| t.to_string()))
            .collect();
        let start = own.find('(')?;
        let end = own[start..].find(')')? + start;
        Some(clean(&own[start + 1..end])).filter(|s| !s.is_empty())
    });

    let mut translations = Vec::new();
    let mut source_example = None;
    let mut target_examples = Vec::new();
    for row in rows {
        if let Some(to) = row.select(&sel("td.ToWrd")).next() {
            let pos = to
                .select(&sel("em.POS2"))
                .next()
                .map(|em| clean(&text_of(em)))
                .filter(|s| !s.is_empty());
            let text = translation_text(to);
            let text = clean(&text);
            if !text.is_empty() {
                translations.push(Translation { text, pos });
            }
        }
        if source_example.is_none() {
            if let Some(ex) = row.select(&sel("td.FrEx")).next() {
                source_example = Some(clean(&text_of(ex))).filter(|s| !s.is_empty());
            }
        }
        if let Some(ex) = row.select(&sel("td.ToEx")).next() {
            let ex = clean(&text_of(ex));
            if !ex.is_empty() {
                target_examples.push(ex);
            }
        }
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

/// Text of a translation cell without its part of speech and the hover labels
/// ("SC", "H"...) of Chinese and Japanese entries. Chinese cells repeat the word
/// in simplified then traditional script: keep the first, simplified, group with
/// its pinyin. Japanese cells add a hiragana reading group: drop it.
fn translation_text(cell: ElementRef) -> String {
    let cell = cell.select(&sel("span.zhgroup")).next().unwrap_or(cell);
    let mut out = String::new();
    push_visible_text(cell, &mut out);
    clean(&out)
}

fn push_visible_text(el: ElementRef, out: &mut String) {
    for child in el.children() {
        if let Some(text) = child.value().as_text() {
            out.push_str(text);
        } else if let Some(child) = ElementRef::wrap(child) {
            let e = child.value();
            let skip = (e.name() == "em" && has_class(e, "POS2"))
                || has_class(e, "tooltip")
                || has_class(e, "jagroup");
            if !skip {
                push_visible_text(child, out);
            }
        }
    }
}

fn has_class(e: &scraper::node::Element, class: &str) -> bool {
    e.has_class(class, scraper::CaseSensitivity::CaseSensitive)
}

fn sel(css: &str) -> Selector {
    Selector::parse(css).expect("static selector")
}

fn text_of(el: ElementRef) -> String {
    el.text().collect()
}

/// Collapse whitespace (including &nbsp;) and drop WordReference's "⇒" phrasal-verb marker.
fn clean(s: &str) -> String {
    s.replace('⇒', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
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
    fn clean_collapses_whitespace_and_arrows() {
        assert_eq!(clean("  look\u{a0}up⇒ \n"), "look up");
    }
}
