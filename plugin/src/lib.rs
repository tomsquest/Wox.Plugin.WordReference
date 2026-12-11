//! WordReference plugin for Wox.
//!
//! Each row of the "dictionaries" setting maps a trigger keyword to a
//! dictionary; the plugin registers those keywords at runtime. The manifest
//! keyword `wr` shows help: the configured keywords and the rows that fail.

mod config;
mod preview;
mod triggers;

use config::{Config, Problem};
use std::sync::Arc;
use wordreference::{
    parse, translation_url, Dictionary, Page, Section, COOKIE_HEADER, FORUM_ANCHOR,
};
use wox_plugin::*;

/// The plugin logo, also shown on its results.
const LOGO: &str = "assets/logo.png";

#[derive(Default)]
struct WordReferencePlugin;

impl WoxPlugin for WordReferencePlugin {
    fn init(&mut self, ctx: &Context, api: &WoxApi, _params: InitParams) -> PluginResult<()> {
        api.on_setting_changed(ctx, |_, _, key, value| {
            if key == config::SETTING_KEY {
                sync_keywords(&config::parse(&value));
            }
        });
        sync_keywords(&load_config(ctx, api));
        Ok(())
    }

    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        let config = load_config(ctx, api);
        Ok(match config.dictionary_for(&query.trigger_keyword) {
            Some(dictionary) => translate(ctx, api, dictionary, query.search.trim()),
            None => help(ctx, api, &config),
        })
    }
}

fn load_config(ctx: &Context, api: &WoxApi) -> Config {
    config::parse(&api.get_setting(ctx, config::SETTING_KEY))
}

/// Register the table's keywords. Returns the ones Wox refused.
fn sync_keywords(config: &Config) -> Vec<String> {
    let wanted: Vec<&str> = config.rows.iter().map(|r| r.keyword.as_str()).collect();
    triggers::sync(&wanted)
}

fn translate(ctx: &Context, api: &WoxApi, dictionary: Dictionary, word: &str) -> QueryResponse {
    if word.is_empty() {
        return QueryResponse::default();
    }
    let url = translation_url(dictionary.code(), word);
    let response = api.http_fetch(
        ctx,
        HttpFetchOption::new(url.clone())
            .header(COOKIE_HEADER.0, COOKIE_HEADER.1)
            .timeout_ms(4000),
    );
    if ctx.is_canceled() {
        return QueryResponse::default();
    }
    // Parse whatever came back: WordReference answers an unknown word with HTTP 404
    // and a "no translation" page. The HTTP error matters only when the page is unusable.
    match parse(&response.body) {
        Page::Found { sections, forum } => {
            let forum_url = forum.then(|| Arc::from(format!("{url}{FORUM_ANCHOR}")));
            translation_results(ctx, api, url.into(), forum_url, &sections)
        }
        Page::NotFound => message(
            format_translation(ctx, api, "i18n:no_translation_title", &[word]),
            "i18n:no_translation_subtitle",
        ),
        Page::Unrecognized => match request_error(&response) {
            Some(reason) => message("i18n:request_failed_title", reason),
            None => message("i18n:unrecognized_title", "i18n:unrecognized_subtitle"),
        },
    }
}

/// Why the request failed ("HTTP 503", "timeout"...), or None when it succeeded.
fn request_error(response: &HttpFetchResult) -> Option<String> {
    if response.success {
        None
    } else if response.status_code > 0 {
        Some(format!("HTTP {}", response.status_code))
    } else {
        Some(response.err_msg.clone())
    }
}

fn translation_results(
    ctx: &Context,
    api: &WoxApi,
    url: Arc<str>,
    forum_url: Option<Arc<str>>,
    sections: &[Section],
) -> QueryResponse {
    let traditional_label = api.get_translation(ctx, "i18n:preview_traditional");
    let mut results = Vec::new();
    for (section_index, section) in sections.iter().enumerate() {
        let group = section_group(&section.title);
        for entry in &section.entries {
            let subtitle = entry_subtitle(entry);
            for (index, translation) in entry.translations.iter().enumerate() {
                let page = url.clone();
                let open = api
                    .action(ctx, "i18n:action_open", move |ctx, api, _| {
                        api.open_url(ctx, OpenUrlOption::new(&*page));
                    })
                    .with_default(true);
                let text = translation.text.clone();
                let copy = api.action(ctx, "i18n:action_copy", move |ctx, api, _| {
                    api.copy(ctx, CopyParams::text(&text))
                });
                let mut actions = vec![open, copy];
                if let Some(forum_url) = forum_url.clone() {
                    actions.push(api.action(ctx, "i18n:action_forum", move |ctx, api, _| {
                        api.open_url(ctx, OpenUrlOption::new(&*forum_url));
                    }));
                }
                let preview = preview::entry(entry, index, &traditional_label);
                let title = match &translation.pos {
                    Some(pos) => format!("{} ({pos})", translation.text),
                    None => translation.text.clone(),
                };
                // Keep WordReference's order: earlier results rank higher.
                let score = 10_000 - results.len() as i64;
                results.push(
                    simple_result(title, subtitle.clone(), logo())
                        .with_group(group.clone(), 100 - section_index as i64)
                        .with_score(score)
                        .with_preview(WoxPreview::markdown(preview))
                        .with_actions(actions),
                );
            }
        }
    }
    QueryResponse::from_results(results)
}

/// "cat n · feline: domestic · animal domestique"
fn entry_subtitle(entry: &wordreference::Entry) -> String {
    let mut subtitle = entry.source.clone();
    if let Some(pos) = &entry.source_pos {
        subtitle.push(' ');
        subtitle.push_str(pos);
    }
    for gloss in [&entry.context, &entry.sense].into_iter().flatten() {
        subtitle.push_str(" · ");
        subtitle.push_str(gloss);
    }
    subtitle
}

/// Translate WordReference's English section titles; keep unknown ones as they are.
fn section_group(title: &str) -> String {
    match title {
        "Principal Translations" => "i18n:section_principal".into(),
        "Additional Translations" => "i18n:section_additional".into(),
        "Compound Forms" => "i18n:section_compound".into(),
        "Phrasal verbs" => "i18n:section_phrasal".into(),
        other => other.into(),
    }
}

fn help(ctx: &Context, api: &WoxApi, config: &Config) -> QueryResponse {
    let refused = sync_keywords(config);
    if config.is_empty() {
        return message("i18n:help_empty_title", "i18n:help_empty_subtitle");
    }
    let row_title = api.get_translation(ctx, "i18n:help_row_title");
    let unavailable_title = api.get_translation(ctx, "i18n:help_unavailable_title");
    let mut results = Vec::new();
    for row in &config.rows {
        if refused.contains(&row.keyword) {
            results.push(simple_result(
                fill(&unavailable_title, &[&row.keyword]),
                "i18n:help_unavailable_subtitle",
                warning(),
            ));
            continue;
        }
        let prefix = format!("{} ", row.keyword);
        let start = api
            .action(ctx, "i18n:action_start_typing", move |ctx, api, _| {
                api.change_query(ctx, PlainQuery::input(&prefix));
            })
            .with_default(true)
            .with_prevent_hide(true);
        results.push(
            simple_result(
                fill(&row_title, &[&row.keyword]),
                dictionary_label(row.dictionary),
                logo(),
            )
            .with_actions(vec![start]),
        );
    }
    for problem in &config.problems {
        let (key, keyword) = match problem {
            Problem::InvalidKeyword(k) => ("i18n:help_invalid_keyword_title", k),
            Problem::DuplicateKeyword(k) => ("i18n:help_duplicate_keyword_title", k),
            Problem::UnknownDictionary(k) => ("i18n:help_unknown_dictionary_title", k),
        };
        results.push(simple_result(
            format_translation(ctx, api, key, &[keyword]),
            "i18n:help_fix_in_settings",
            warning(),
        ));
    }
    QueryResponse::from_results(results)
}

/// i18n key of a dictionary, e.g. "English → French".
fn dictionary_label(dictionary: Dictionary) -> String {
    format!("i18n:dict_{}", dictionary.code())
}

fn logo() -> WoxImage {
    WoxImage::relative_path(LOGO)
}

fn warning() -> WoxImage {
    WoxImage::emoji("⚠️")
}

fn simple_result(
    title: impl Into<String>,
    subtitle: impl Into<String>,
    icon: WoxImage,
) -> QueryResult {
    QueryResult::new(title)
        .with_subtitle(subtitle)
        .with_icon(icon)
}

fn message(title: impl Into<String>, subtitle: impl Into<String>) -> QueryResponse {
    QueryResponse::from_results(vec![simple_result(title, subtitle, logo())])
}

/// Translate `key` (an "i18n:" key) and fill its `%s` placeholders in order.
fn format_translation(ctx: &Context, api: &WoxApi, key: &str, args: &[&str]) -> String {
    fill(&api.get_translation(ctx, key), args)
}

fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut parts = template.split("%s");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for part in parts {
        out.push_str(args.next().copied().unwrap_or(""));
        out.push_str(part);
    }
    out
}

export_wox_plugin!(WordReferencePlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_placeholders_in_order() {
        assert_eq!(
            fill("No translation for \"%s\"", &["chat"]),
            "No translation for \"chat\""
        );
        assert_eq!(fill("%s <word>", &["wre"]), "wre <word>");
        assert_eq!(fill("no placeholder", &["x"]), "no placeholder");
        assert_eq!(fill("%s and %s", &["a"]), "a and ");
    }

    #[test]
    fn subtitle_joins_glosses() {
        let entry = wordreference::Entry {
            source: "cat".into(),
            source_pos: Some("n".into()),
            context: Some("feline: domestic".into()),
            sense: Some("animal domestique".into()),
            translations: vec![],
            source_example: None,
            target_examples: vec![],
        };
        assert_eq!(
            entry_subtitle(&entry),
            "cat n · feline: domestic · animal domestique"
        );
    }

    #[test]
    fn request_error_names_the_failure() {
        let response = |success, status_code, err_msg: &str| HttpFetchResult {
            success,
            status_code,
            err_msg: err_msg.into(),
            ..Default::default()
        };
        // A 404 "no translation" page is not a failure: it is parsed first.
        assert_eq!(request_error(&response(true, 200, "")), None);
        assert_eq!(
            request_error(&response(false, 418, "")).as_deref(),
            Some("HTTP 418")
        );
        assert_eq!(
            request_error(&response(false, 0, "timeout")).as_deref(),
            Some("timeout")
        );
    }

    #[test]
    fn every_dictionary_has_an_english_label() {
        let english: serde_json::Value =
            serde_json::from_str(include_str!("../../lang/en_US.json")).unwrap();
        for dictionary in wordreference::DICTIONARIES {
            let label = dictionary_label(*dictionary);
            let key = label.strip_prefix("i18n:").unwrap();
            assert!(english[key].is_string(), "missing {key}");
        }
    }

    #[test]
    fn known_sections_are_translated() {
        assert_eq!(section_group("Compound Forms"), "i18n:section_compound");
        assert_eq!(section_group("Phrasal verbs"), "i18n:section_phrasal");
        assert_eq!(section_group("Something New"), "Something New");
    }
}
