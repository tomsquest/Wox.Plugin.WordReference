//! The "dictionaries" table setting: rows of trigger keyword → dictionary.

use serde::Deserialize;
use wordreference::Dictionary;

/// Setting key of the table, as declared in plugin.json.
pub const SETTING_KEY: &str = "dictionaries";

/// Keyword of the manifest, which shows the help. A row cannot take it over.
pub const HELP_KEYWORD: &str = "wr";

/// One table row, as Wox stores it: column keys from plugin.json. A missing or
/// null cell reads as empty, so one bad cell does not discard the whole table.
#[derive(Deserialize)]
struct StoredRow {
    #[serde(rename = "Keyword", default)]
    keyword: Option<String>,
    #[serde(rename = "Dictionary", default)]
    dictionary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub keyword: String,
    pub dictionary: Dictionary,
}

/// A row the plugin cannot use, reported by the `wr` help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Empty, `*`, containing whitespace, or the help keyword `wr`.
    InvalidKeyword(String),
    /// The dictionary is missing or no longer offered.
    UnknownDictionary(String),
    /// An earlier row already uses this keyword.
    DuplicateKeyword(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub rows: Vec<Row>,
    pub problems: Vec<Problem>,
}

impl Config {
    /// No row at all, valid or not: the help invites the user to fill the table.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.problems.is_empty()
    }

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
        let keyword = row.keyword.unwrap_or_default().trim().to_string();
        if keyword.is_empty()
            || keyword == "*"
            || keyword == HELP_KEYWORD
            || keyword.contains(char::is_whitespace)
        {
            config.problems.push(Problem::InvalidKeyword(keyword));
        } else if config.rows.iter().any(|r| r.keyword == keyword) {
            config.problems.push(Problem::DuplicateKeyword(keyword));
        } else if let Some(dictionary) =
            Dictionary::find(row.dictionary.as_deref().unwrap_or_default().trim())
        {
            config.rows.push(Row {
                keyword,
                dictionary,
            });
        } else {
            config.problems.push(Problem::UnknownDictionary(keyword));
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
        assert!(parse("[]").is_empty());
        // Only broken rows: the help lists them instead of the empty-table message.
        assert!(!parse(r#"[{"Keyword":"","Dictionary":"enfr"}]"#).is_empty());
    }

    #[test]
    fn help_keyword_is_the_only_manifest_keyword() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../plugin.json")).unwrap();
        assert_eq!(
            manifest["TriggerKeywords"],
            serde_json::json!([HELP_KEYWORD])
        );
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
                {"Keyword":"wry"},
                {"Keyword":"wrz","Dictionary":null},
                {"Keyword":"wr","Dictionary":"enfr"}
            ]"#,
        );
        assert_eq!(config.rows, vec![row("wre", "enfr")]);
        assert_eq!(
            config.problems,
            vec![
                Problem::DuplicateKeyword("wre".into()),
                Problem::InvalidKeyword("w r".into()),
                Problem::InvalidKeyword("".into()),
                Problem::UnknownDictionary("wrx".into()),
                Problem::UnknownDictionary("wry".into()),
                Problem::UnknownDictionary("wrz".into()),
                Problem::InvalidKeyword("wr".into()),
            ]
        );
    }
}
