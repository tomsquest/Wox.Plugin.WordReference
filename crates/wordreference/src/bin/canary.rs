//! Live check against www.wordreference.com, run daily by CI.
//!
//! Fails (exit code 1) when a known word no longer yields translations: the site
//! blocks us, changed its anti-bot challenge, or changed its HTML layout.

use std::process::ExitCode;
use std::time::Duration;
use wordreference::{parse, translation_url, Page, COOKIE_HEADER};

/// (dictionary, word, a translation that must appear)
const PROBES: &[(&str, &str, &str)] = &[
    ("enfr", "cat", "chat"),
    ("fren", "chat", "cat"),
    ("fren", "pomme de terre", "potato"),
];

fn main() -> ExitCode {
    // Honour HTTPS_PROXY and the system trust store, so the canary also runs behind a proxy.
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .try_proxy_from_env(true)
        .build();
    let mut failures = 0;
    for (dict, word, expected) in PROBES {
        let url = translation_url(dict, word);
        let response = agent
            .get(&url)
            .set(COOKIE_HEADER.0, COOKIE_HEADER.1)
            .set("User-Agent", "Wox") // What Wox's HttpFetch sends (wox.core/plugin/api_http.go).
            .call();
        // An error status still carries a page worth parsing (404 = "no translation").
        let outcome = match response {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => {
                let status = resp.status();
                match resp.into_string() {
                    Ok(body) => {
                        check(&body, expected).map_err(|why| format!("HTTP {status}, {why}"))
                    }
                    Err(e) => Err(format!("HTTP {status}, cannot read body: {e}")),
                }
            }
            Err(e) => Err(format!("request failed: {e}")),
        };
        match outcome {
            Ok(n) => println!("ok   {dict} {word:?}: {n} translations"),
            Err(why) => {
                failures += 1;
                println!("FAIL {dict} {word:?}: {why} ({url})");
            }
        }
    }
    if failures > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn check(body: &str, expected: &str) -> Result<usize, String> {
    match parse(body) {
        Page::Found { sections, .. } => {
            let all: Vec<&str> = sections
                .iter()
                .flat_map(|s| &s.entries)
                .flat_map(|e| &e.translations)
                .map(|t| t.text.as_str())
                .collect();
            if all.iter().any(|t| t.contains(expected)) {
                Ok(all.len())
            } else {
                Err(format!("{expected:?} missing from {all:?}"))
            }
        }
        Page::NotFound => Err("page says no translation found".into()),
        Page::Unrecognized => Err("unrecognized page (layout change or anti-bot challenge)".into()),
    }
}
