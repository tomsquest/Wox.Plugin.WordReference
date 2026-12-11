//! Markdown preview of a dictionary entry, shown beside the selected translation.

use wordreference::Entry;

/// The entry of the selected translation: headword, glosses, every translation
/// (the selected one in bold) with its reading, and the examples.
///
/// ```text
/// ### cat *n*
/// feline: domestic · *animal domestique*
/// - **chat, chatte** *nm, nf*
/// > My aunt has a black cat.
/// > Ma tante a un chat noir.
/// ```
pub fn entry(entry: &Entry, selected: usize, traditional_label: &str) -> String {
    let mut md = format!("### {}", escape(&entry.source));
    if let Some(pos) = &entry.source_pos {
        md += &format!(" *{}*", escape(pos));
    }
    md += "\n\n";

    let glosses: Vec<String> = [
        entry.context.as_deref().map(escape),
        entry.sense.as_deref().map(|s| format!("*{}*", escape(s))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !glosses.is_empty() {
        md += &glosses.join(" · ");
        md += "\n\n";
    }

    for (i, t) in entry.translations.iter().enumerate() {
        let text = escape(&t.text);
        md += &if i == selected {
            format!("- **{text}**")
        } else {
            format!("- {text}")
        };
        if let Some(pos) = &t.pos {
            md += &format!(" *{}*", escape(pos));
        }
        if let Some(reading) = &t.reading {
            md += &format!(" · {}", escape(reading));
        }
        if let Some(traditional) = &t.traditional {
            md += &format!(" · {}: {}", escape(traditional_label), escape(traditional));
        }
        md += "\n";
    }

    let examples: Vec<&String> = entry
        .source_example
        .iter()
        .chain(&entry.target_examples)
        .collect();
    if !examples.is_empty() {
        md += "\n";
        let quoted: Vec<String> = examples
            .iter()
            .map(|e| format!("> {}", escape(e)))
            .collect();
        md += &quoted.join("\n>\n");
        md += "\n";
    }
    md
}

/// Backslash-escape the characters Markdown could read as syntax ("[sb]", "*", "<").
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\`*_{}[]()<>#+-!|~&".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordreference::Translation;

    fn translation(text: &str, pos: Option<&str>) -> Translation {
        Translation {
            text: text.into(),
            pos: pos.map(Into::into),
            reading: None,
            traditional: None,
        }
    }

    #[test]
    fn shows_the_whole_entry_with_the_selection_in_bold() {
        let entry = Entry {
            source: "cat".into(),
            source_pos: Some("n".into()),
            context: Some("feline: domestic".into()),
            sense: Some("animal domestique".into()),
            translations: vec![
                translation("chat, chatte", Some("nm, nf")),
                translation("matou", None),
            ],
            source_example: Some("My aunt has a black cat.".into()),
            target_examples: vec!["Ma tante a un chat noir.".into()],
        };
        assert_eq!(
            super::entry(&entry, 1, "Traditional"),
            "### cat *n*\n\n\
             feline: domestic · *animal domestique*\n\n\
             - chat, chatte *nm, nf*\n\
             - **matou**\n\n\
             > My aunt has a black cat.\n>\n> Ma tante a un chat noir.\n"
        );
    }

    #[test]
    fn shows_reading_and_traditional_spelling() {
        let entry = Entry {
            source: "store".into(),
            source_pos: None,
            context: None,
            sense: None,
            translations: vec![Translation {
                reading: Some("chǔ cáng".into()),
                traditional: Some("儲藏".into()),
                ..translation("储藏", None)
            }],
            source_example: None,
            target_examples: vec![],
        };
        assert_eq!(
            super::entry(&entry, 0, "Traditional"),
            "### store\n\n- **储藏** · chǔ cáng · Traditional: 儲藏\n"
        );
    }

    #[test]
    fn escapes_markdown_syntax() {
        assert_eq!(
            escape("minding [sb] else's *cat*"),
            r"minding \[sb\] else's \*cat\*"
        );
    }
}
