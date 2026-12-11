//! WordReference plugin for Wox.
//!
//! Prototype scope: fixed trigger keywords `wre` (English → French) and `wrf`
//! (French → English). The user-configured table of keywords and dictionaries,
//! registered at runtime, comes later.

use wordreference::{parse, translation_url, Page, COOKIE_HEADER};
use wox_plugin::*;

#[derive(Default)]
struct WordReferencePlugin;

fn dictionary_for(keyword: &str) -> Option<&'static str> {
    match keyword {
        "wre" => Some("enfr"),
        "wrf" => Some("fren"),
        _ => None,
    }
}

fn info(title: &str, subtitle: &str) -> QueryResponse {
    QueryResponse::from_results(vec![QueryResult::new(title)
        .with_subtitle(subtitle)
        .with_icon(WoxImage::emoji("📖"))])
}

impl WoxPlugin for WordReferencePlugin {
    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        let Some(dict) = dictionary_for(&query.trigger_keyword) else {
            return Ok(info(
                "WordReference",
                "Type wre <word> (English → French) or wrf <word> (French → English)",
            ));
        };
        let word = query.search.trim();
        if word.is_empty() {
            return Ok(QueryResponse::default());
        }

        let url = translation_url(dict, word);
        let response = api.http_fetch(
            ctx,
            HttpFetchOption::new(url.clone())
                .header(COOKIE_HEADER.0, COOKIE_HEADER.1)
                .timeout_ms(4000),
        );
        if ctx.is_canceled() {
            return Ok(QueryResponse::default());
        }
        // WordReference answers 404 with a "no translation found" page; parse it like any other page.
        if !response.success && response.status_code != 404 {
            let reason = if response.status_code > 0 {
                format!("HTTP {}", response.status_code)
            } else {
                response.err_msg.clone()
            };
            return Ok(info("WordReference request failed", &reason));
        }

        let sections = match parse(&response.body) {
            Page::Found(sections) => sections,
            Page::NotFound => {
                return Ok(info(
                    &format!("No translation for \"{word}\""),
                    "WordReference has no entry",
                ))
            }
            Page::Unrecognized => {
                return Ok(info(
                    "Unrecognized WordReference page",
                    "The site layout or its bot protection may have changed",
                ))
            }
        };

        let mut results = Vec::new();
        for (section_index, section) in sections.iter().enumerate() {
            for (entry_index, entry) in section.entries.iter().enumerate() {
                let mut subtitle = entry.source.clone();
                if let Some(pos) = &entry.source_pos {
                    subtitle.push_str(&format!(" {pos}"));
                }
                for gloss in [&entry.context, &entry.sense].into_iter().flatten() {
                    subtitle.push_str(&format!(" · {gloss}"));
                }
                for (translation_index, translation) in entry.translations.iter().enumerate() {
                    let page = url.clone();
                    let open = api
                        .action(ctx, "Open in WordReference", move |ctx, api, _| {
                            api.open_url(ctx, OpenUrlOption::new(&page));
                        })
                        .with_default(true);
                    let text = translation.text.clone();
                    let copy = api.action(ctx, "Copy translation", move |ctx, api, _| {
                        api.copy(ctx, CopyParams::text(&text))
                    });
                    let title = match &translation.pos {
                        Some(pos) => format!("{} ({pos})", translation.text),
                        None => translation.text.clone(),
                    };
                    // Keep WordReference's order: earlier sections and entries rank higher.
                    let rank = section_index * 1000 + entry_index * 10 + translation_index;
                    results.push(
                        QueryResult::new(title)
                            .with_subtitle(subtitle.clone())
                            .with_icon(WoxImage::emoji("📖"))
                            .with_group(section.title.clone(), 100 - section_index as i64)
                            .with_score(10_000 - rank as i64)
                            .with_actions(vec![open, copy]),
                    );
                }
            }
        }
        Ok(QueryResponse::from_results(results))
    }
}

export_wox_plugin!(WordReferencePlugin);
