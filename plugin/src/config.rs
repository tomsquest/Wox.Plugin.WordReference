//! The "dictionaries" table setting: rows of trigger keyword → dictionary.

use serde::Deserialize;
use wordreference::Dictionary;

/// Setting key of the table, as declared in plugin.json.
pub const SETTING_KEY: &str = "dictionaries";

/// One table row, as Wox stores it: column keys from plugin.json.
#[derive(Deserialize)]
struct StoredRow {
    #[serde(rename = "Keyword", default)]
    keyword: String,
    #[serde(rename = "Dictionary", default)]
    dictionary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub keyword: String,
    pub dictionary: Dictionary,
}

/// A row the plugin cannot use, reported by the `wr` help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Empty, `*`, or containing whitespace: Wox cannot route it.
    InvalidKeyword(String),
    /// The dictionary is missing or no longer offered.
    UnknownDictionary { keyword: String },
    /// An earlier row already uses this keyword.
    DuplicateKeyword(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub rows: Vec<Row>,
    pub problems: Vec<Problem>,
}

impl Config {
    pub fn dictionary_for(&self, keyword: &str) -> Option<Dictionary> {
        self.rows
            .iter()
            .find(|row| row.keyword == keyword)
            .map(|row| row.dictionary)
    }
}

/// Parse the stored table. Unreadable JSON counts as an empty table.
pub fn parse(json: &str) -> Config {
    let stored: Vec<StoredRow> = serde_json::from_str(json).unwrap_or_default();
    let mut config = Config::default();
    for row in stored {
        let keyword = row.keyword.trim().to_string();
        if keyword.is_empty() || keyword == "*" || keyword.contains(char::is_whitespace) {
            config.problems.push(Problem::InvalidKeyword(keyword));
        } else if config.rows.iter().any(|r| r.keyword == keyword) {
            config.problems.push(Problem::DuplicateKeyword(keyword));
        } else if let Some(dictionary) = Dictionary::find(row.dictionary.trim()) {
            config.rows.push(Row {
                keyword,
                dictionary,
            });
        } else {
            config.problems.push(Problem::UnknownDictionary { keyword });
        }
    }
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(keyword: &str, code: &str) -> Row {
        Row {
            keyword: keyword.into(),
            dictionary: Dictionary::find(code).unwrap(),
        }
    }

    #[test]
    fn empty_or_unreadable_table() {
        assert_eq!(parse(""), Config::default());
        assert_eq!(parse("[]"), Config::default());
        assert_eq!(parse("not json"), Config::default());
    }

    #[test]
    fn valid_rows() {
        let config = parse(
            r#"[{"Keyword":"wre","Dictionary":"enfr"},{"Keyword":" wrf ","Dictionary":"fren"}]"#,
        );
        assert_eq!(config.rows, vec![row("wre", "enfr"), row("wrf", "fren")]);
        assert!(config.problems.is_empty());
        assert_eq!(config.dictionary_for("wrf").map(|d| d.code()), Some("fren"));
        assert_eq!(config.dictionary_for("wr"), None);
    }

    #[test]
    fn problems() {
        let config = parse(
            r#"[
                {"Keyword":"wre","Dictionary":"enfr"},
                {"Keyword":"wre","Dictionary":"fren"},
                {"Keyword":"w r","Dictionary":"enfr"},
                {"Keyword":"","Dictionary":"enfr"},
                {"Keyword":"wrx","Dictionary":"xxyy"},
                {"Keyword":"wry"}
            ]"#,
        );
        assert_eq!(config.rows, vec![row("wre", "enfr")]);
        assert_eq!(
            config.problems,
            vec![
                Problem::DuplicateKeyword("wre".into()),
                Problem::InvalidKeyword("w r".into()),
                Problem::InvalidKeyword("".into()),
                Problem::UnknownDictionary {
                    keyword: "wrx".into()
                },
                Problem::UnknownDictionary {
                    keyword: "wry".into()
                },
            ]
        );
    }
}
