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

/// Fragment of the dictionary page's list of forum discussions.
pub const FORUM_ANCHOR: &str = "#threadsHeader";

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
    /// The translation as written, e.g. "chat, chatte" or "房子".
    pub text: String,
    pub pos: Option<String>,
    /// Pronunciation: pinyin for Chinese, hiragana for Japanese.
    pub reading: Option<String>,
    /// Traditional Chinese spelling, when it differs from the simplified `text`.
    pub traditional: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// The word has at least one dictionary entry.
    Found {
        sections: Vec<Section>,
        /// The page lists forum discussions about the word, at [`FORUM_ANCHOR`].
        forum: bool,
    },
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
        let forum = doc.select(selector!("#threadsHeader")).next().is_some();
        return Page::Found { sections, forum };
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
                translations.push(Translation {
                    pos: first_text(to, selector!("em.POS2")),
                    reading: reading(to, &text),
                    traditional: traditional(to).filter(|t| is_other_spelling(&text, t)),
                    text,
                });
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
/// labels ("SC", "H"...), the pinyin, and everything after the first line break,
/// where Chinese repeats the word in traditional script and Japanese adds its reading.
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
            let hidden = (e.name() == "em" && has_class(e, "POS2"))
                || has_class(e, "tooltip")
                || has_class(e, "pinyintxt");
            if !hidden && !push_first_line(child, out) {
                return false;
            }
        }
    }
    true
}

/// Reading of a translation: hiragana as given, or the pinyin that matches `text`.
fn reading(cell: ElementRef, text: &str) -> Option<String> {
    if let Some(kana) = first_text(cell, selector!(".hiraganatxt")) {
        return Some(kana).filter(|kana| kana != text);
    }
    pinyin_for(text, &first_text(cell, selector!(".pinyintxt"))?)
}

/// The pinyin of `text`, taken from WordReference's pinyin field. That field
/// sometimes starts with the readings of the entry's earlier translations
/// ("fáng zi ，zhù zhái" for 住宅), or covers only some of the words: keep its
/// last items, one per comma-separated item of `text`, and only if each has one
/// syllable per Chinese character.
fn pinyin_for(text: &str, pinyin: &str) -> Option<String> {
    let words: Vec<&str> = list_items(text).collect();
    let readings: Vec<&str> = list_items(pinyin).collect();
    let readings = &readings[readings.len().checked_sub(words.len())?..];
    let aligned = words
        .iter()
        .zip(readings)
        .all(|(word, reading)| han_count(word) == reading.split_whitespace().count());
    (aligned && !readings.is_empty()).then(|| readings.join(", "))
}

fn list_items(s: &str) -> impl Iterator<Item = &str> {
    s.split(['，', ','])
        .map(str::trim)
        .filter(|item| !item.is_empty())
}

fn han_count(s: &str) -> usize {
    s.chars()
        .filter(|c| {
            matches!(*c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FFFF)
        })
        .count()
}

/// The traditional Chinese line of a translation cell, without its "TC" label.
fn traditional(cell: ElementRef) -> Option<String> {
    let group = cell
        .select(selector!(".zhgroup"))
        .find(|group| group.select(selector!(".traditional")).next().is_some())?;
    let mut out = String::new();
    push_first_line(group, &mut out);
    nonempty(clean(&out))
}

/// True when `traditional` spells all of `simplified` differently. WordReference
/// sometimes gives the traditional form of the first word only ("商店" for "商店，店铺").
fn is_other_spelling(simplified: &str, traditional: &str) -> bool {
    traditional != simplified && han_count(traditional) == han_count(simplified)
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
    fn pinyin_keeps_the_readings_of_the_translation() {
        assert_eq!(pinyin_for("房子", "fáng zi").as_deref(), Some("fáng zi"));
        // Earlier translations' readings come first.
        assert_eq!(
            pinyin_for("住宅", "fáng zi ，zhù zhái").as_deref(),
            Some("zhù zhái")
        );
        assert_eq!(
            pinyin_for("一队，一组", "yí duì，yì zǔ").as_deref(),
            Some("yí duì, yì zǔ")
        );
        assert_eq!(
            pinyin_for("为...提供工作场所", "wèi tí gōng gōng zuò chǎng suǒ").as_deref(),
            Some("wèi tí gōng gōng zuò chǎng suǒ")
        );
        // Fewer readings than words, or syllables that do not match: no reading.
        assert_eq!(pinyin_for("挨家挨户的，逐户的", "āi jiā āi hù de"), None);
        assert_eq!(pinyin_for("住宅", "zhù"), None);
        assert_eq!(pinyin_for("舍", ""), None);
    }

    #[test]
    fn traditional_must_cover_the_whole_translation() {
        assert!(is_other_spelling("储藏", "儲藏"));
        assert!(!is_other_spelling("房子", "房子"));
        assert!(!is_other_spelling("商店，店铺", "商店"));
    }

    #[test]
    fn clean_collapses_whitespace_and_arrows() {
        assert_eq!(clean("  look\u{a0}up⇒ \n"), "look up");
    }
}
