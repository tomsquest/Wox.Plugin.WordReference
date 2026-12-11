//! Runtime trigger keywords: one per row of the dictionaries table.
//!
//! wox-plugin 0.1.2 has no wrapper for these host methods, so they go through
//! its public `call_wox_api`. Replace them when the SDK gains wrappers.

use serde::{Deserialize, Serialize};
use wox_plugin::abi::call_wox_api;

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct KeywordOption<'a> {
    keyword: &'a str,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct SuccessResult {
    success: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct TriggerKeywordsResult {
    trigger_keywords: Vec<String>,
}

/// The plugin's effective trigger keywords: manifest (or user override) and runtime ones.
fn effective() -> Vec<String> {
    #[derive(Serialize)]
    struct NoOption {}
    call_wox_api::<_, TriggerKeywordsResult>("GetTriggerKeywords", &NoOption {})
        .map(|r| r.trigger_keywords)
        .unwrap_or_default()
}

/// Register a runtime keyword. False when it is invalid or another enabled plugin owns it.
/// Debounce is inherited from the plugin's `debounce` feature.
fn register(keyword: &str) -> bool {
    call_wox_api::<_, SuccessResult>("RegisterTriggerKeyword", &KeywordOption { keyword })
        .map(|r| r.success)
        .unwrap_or(false)
}

/// Remove a runtime keyword. A keyword from the manifest is left alone by Wox.
fn unregister(keyword: &str) {
    let _ =
        call_wox_api::<_, SuccessResult>("UnregisterTriggerKeyword", &KeywordOption { keyword });
}

/// Make the runtime keywords match `wanted`. Returns the keywords Wox refused.
/// Keywords already routed to the plugin cost no host call.
pub fn sync(wanted: &[&str]) -> Vec<String> {
    let current = effective();
    for keyword in stale(&current, wanted) {
        unregister(keyword);
    }
    missing(&current, wanted)
        .into_iter()
        .filter(|keyword| !register(keyword))
        .map(String::from)
        .collect()
}

/// Wanted keywords not yet routed to the plugin.
fn missing<'a>(current: &[String], wanted: &[&'a str]) -> Vec<&'a str> {
    wanted
        .iter()
        .copied()
        .filter(|keyword| !current.iter().any(|c| c == keyword))
        .collect()
}

/// Keywords currently routed to the plugin that no row wants any more.
fn stale<'a>(current: &'a [String], wanted: &[&str]) -> Vec<&'a str> {
    current
        .iter()
        .map(String::as_str)
        .filter(|keyword| *keyword != "*" && !wanted.contains(keyword))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_keywords() {
        let current = ["wr", "wre", "old", "*"].map(String::from);
        // "wr" comes from the manifest: unregistering it is a no-op in Wox.
        assert_eq!(stale(&current, &["wre", "wrf"]), vec!["wr", "old"]);
    }

    #[test]
    fn missing_keywords() {
        let current = ["wr", "wre"].map(String::from);
        assert_eq!(missing(&current, &["wre", "wrf"]), vec!["wrf"]);
    }
}
