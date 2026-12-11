use wordreference::{parse, Page};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn sections(name: &str) -> Vec<wordreference::Section> {
    match parse(&fixture(name)) {
        Page::Found { sections, .. } => sections,
        other => panic!("{name}: expected entries, got {other:?}"),
    }
}

#[test]
fn english_to_french_cat() {
    let sections = sections("enfr-cat.html");
    assert_eq!(sections[0].title, "Principal Translations");
    let first = &sections[0].entries[0];
    assert_eq!(first.source, "cat");
    assert_eq!(first.source_pos.as_deref(), Some("n"));
    assert_eq!(first.context.as_deref(), Some("feline: domestic"));
    assert_eq!(first.sense.as_deref(), Some("animal domestique"));
    assert_eq!(first.translations[0].text, "chat, chatte");
    assert_eq!(first.translations[0].pos.as_deref(), Some("nm, nf"));
    assert_eq!(
        first.source_example.as_deref(),
        Some(
            "My aunt has a black cat. My cat is getting old; she doesn't go out hunting any more."
        )
    );
    assert_eq!(first.target_examples.len(), 1);

    let second = &sections[0].entries[1];
    assert_eq!(second.context.as_deref(), Some("feline: wild, big"));
    assert_eq!(second.translations[0].text, "félin, félidé");
}

#[test]
fn context_keeps_placeholders_and_drops_labels() {
    let entries: Vec<_> = sections("enfr-cat.html")
        .into_iter()
        .flat_map(|s| s.entries)
        .collect();
    let context = |source: &str| {
        entries
            .iter()
            .find(|e| e.source == source)
            .and_then(|e| e.context.clone())
    };
    assert_eq!(
        context("cat sitting").as_deref(),
        Some("minding [sb] else's cat")
    );
    // "figurative, informal" is a register label before the parentheses.
    assert_eq!(
        context("the cat's meow (US), the cat's whiskers (UK)").as_deref(),
        Some("person: important")
    );
}

#[test]
fn sections_keep_the_page_order() {
    let titles: Vec<String> = sections("enfr-cat.html")
        .into_iter()
        .map(|s| s.title)
        .collect();
    assert_eq!(
        titles,
        [
            "Principal Translations",
            "Additional Translations",
            "Phrasal verbs",
            "Compound Forms"
        ]
    );
}

#[test]
fn tables_with_the_same_title_form_one_section() {
    // 房子 has two headwords, each with its own "Principal Translations" and
    // "Compound Forms" tables.
    let sections = sections("zhen-house.html");
    let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Principal Translations", "Compound Forms"]);
    assert_eq!(sections[0].entries.len(), 4);
}

#[test]
fn entry_groups_its_rows() {
    // One entry spans several rows: one per translation, then the examples.
    let sections = sections("fren-chat.html");
    let first = &sections[0].entries[0];
    let texts: Vec<&str> = first.translations.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["cat", "puss, pussy", "tom, tomcat"]);
    assert_eq!(
        first.source_example.as_deref(),
        Some("Mon chat aime chasser les souris.")
    );
    assert_eq!(sections[0].entries[1].source, "chat");
    assert_eq!(
        sections[0].entries[1].context.as_deref(),
        Some("jeu enfantin de poursuite")
    );
}

#[test]
fn multi_word_query() {
    let sections = sections("fren-pomme-de-terre.html");
    assert!(sections[0].entries[0]
        .translations
        .iter()
        .any(|t| t.text.contains("potato")));
}

#[test]
fn unknown_word() {
    assert_eq!(parse(&fixture("enfr-zzqxv.html")), Page::NotFound);
}

#[test]
fn challenge_page_is_unrecognized() {
    let challenge = "<html><head><script>document.cookie='nginx_wr_human=1';location.reload();</script></head></html>";
    assert_eq!(parse(challenge), Page::Unrecognized);
}

#[test]
fn lists_forum_discussions() {
    assert!(matches!(
        parse(&fixture("enfr-cat.html")),
        Page::Found { forum: true, .. }
    ));
}

#[test]
fn chinese_separates_simplified_pinyin_and_traditional() {
    let sections = sections("enzh-house.html");
    let translations = &sections[0].entries[0].translations;
    assert_eq!(translations[0].text, "房子");
    assert_eq!(translations[0].reading.as_deref(), Some("fáng zi"));
    // Same spelling in both scripts.
    assert_eq!(translations[0].traditional, None);
    // WordReference prefixes 住宅's pinyin with 房子's.
    assert_eq!(translations[1].text, "住宅");
    assert_eq!(translations[1].reading.as_deref(), Some("zhù zhái"));

    let all: Vec<_> = sections
        .iter()
        .flat_map(|s| &s.entries)
        .flat_map(|e| &e.translations)
        .collect();
    assert!(
        all.iter().any(|t| t.traditional.is_some()),
        "no traditional spelling differs from the simplified one"
    );
}

#[test]
fn japanese_separates_reading_and_drops_labels() {
    let sections = sections("enja-house.html");
    let translation = &sections[0].entries[0].translations[0];
    assert_eq!(
        translation.text,
        "家 、 家屋 、 住居 、 住まい 、 住宅 、 住み家"
    );
    assert_eq!(translation.pos.as_deref(), Some("名"));
    assert_eq!(
        translation.reading.as_deref(),
        Some("いえ 、 かおく 、 じゅうきょ 、 すまい 、 じゅうたく 、 すみか")
    );
}
