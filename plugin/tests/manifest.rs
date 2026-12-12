//! Keep plugin.json, the lang/ files and the code in step.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read_json(path: PathBuf) -> Value {
    serde_json::from_str(&fs::read_to_string(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn keys(lang: &Value) -> BTreeSet<String> {
    lang.as_object().unwrap().keys().cloned().collect()
}

/// Every `i18n:` key used by the manifest and the plugin's code.
fn used_keys() -> BTreeSet<String> {
    let mut text = fs::read_to_string(root().join("plugin.json")).unwrap();
    for file in fs::read_dir(root().join("plugin/src")).unwrap() {
        text += &fs::read_to_string(file.unwrap().path()).unwrap();
    }
    let mut keys = BTreeSet::new();
    for chunk in text.split("i18n:").skip(1) {
        let key: String = chunk
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        // `format!("i18n:{key}")` and `format!("i18n:dict_{}", ...)` build keys at runtime.
        if !key.is_empty() && !key.ends_with('_') {
            keys.insert(key);
        }
    }
    keys
}

#[test]
fn english_has_every_used_key() {
    let english = keys(&read_json(root().join("lang/en_US.json")));
    let missing: Vec<_> = used_keys().difference(&english).cloned().collect();
    assert!(missing.is_empty(), "missing in en_US.json: {missing:?}");
}

#[test]
fn every_language_has_the_english_keys() {
    let english = keys(&read_json(root().join("lang/en_US.json")));
    for file in fs::read_dir(root().join("lang")).unwrap() {
        let path = file.unwrap().path();
        let lang = keys(&read_json(path.clone()));
        assert_eq!(lang, english, "{}", path.display());
    }
}

#[test]
fn dropdown_lists_every_dictionary() {
    let manifest = read_json(root().join("plugin.json"));
    let options = &manifest["SettingDefinitions"][0]["Value"]["Columns"][1]["SelectOptions"];
    let values: Vec<&str> = options
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["Value"].as_str().unwrap())
        .collect();
    let codes: Vec<&str> = wordreference::DICTIONARIES
        .iter()
        .map(|d| d.code())
        .collect();
    assert_eq!(values, codes);
    for option in options.as_array().unwrap() {
        let code = option["Value"].as_str().unwrap();
        assert_eq!(option["Label"], format!("i18n:dict_{code}"));
    }
}

#[test]
fn translations_keep_the_placeholders() {
    let english = read_json(root().join("lang/en_US.json"));
    for file in fs::read_dir(root().join("lang")).unwrap() {
        let path = file.unwrap().path();
        let lang = read_json(path.clone());
        for (key, value) in english.as_object().unwrap() {
            let count = |v: &Value| v.as_str().unwrap().matches("%s").count();
            assert_eq!(count(&lang[key]), count(value), "{} {key}", path.display());
        }
    }
}

#[test]
fn dropdown_is_sorted_by_english_name() {
    let english = read_json(root().join("lang/en_US.json"));
    let manifest = read_json(root().join("plugin.json"));
    let options = &manifest["SettingDefinitions"][0]["Value"]["Columns"][1]["SelectOptions"];
    // "English → French" sorts as ("English", "French"): source, then target.
    let names: Vec<Vec<String>> = options
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            let key = format!("dict_{}", o["Value"].as_str().unwrap());
            english[&key]
                .as_str()
                .unwrap()
                .split(" → ")
                .map(String::from)
                .collect()
        })
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}
