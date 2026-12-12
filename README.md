# Wox.Plugin.WordReference

Translate words in [Wox](https://github.com/Wox-launcher/Wox) with the
[WordReference](https://www.wordreference.com) dictionaries.

![wrc store: the English → Chinese translations of store, with the preview of the first one](assets/screenshot.png)

## What it does

- Type a keyword, a space, then a word: `wrc store` → the Chinese translations of *store*.
- One result per translation:
  - **Enter**: open the entry on WordReference.
  - **Action panel**: copy the translation, or open the forum discussions about the word.
- **Preview**: the whole entry, with other translations and examples.
  For Chinese and Japanese, the reading (pinyin, hiragana) and the traditional spelling.
- 42 bilingual dictionaries: most pair a language with English, a few pair Spanish,
  French, Italian, German and Portuguese directly (no German → French, for example).
- Requires Wox 2.5.2+ (WASM plugins). Sandboxed: can only reach `www.wordreference.com`.

## Configure the dictionaries

**Settings → Plugins → WordReference → Dictionaries**: one row per keyword.

| Keyword | Dictionary | Then type |
| --- | --- | --- |
| `wrc` | English → Chinese | `wrc store` |
| `wre` | Chinese → English | `wre 商店` |

- A keyword cannot be empty, contain a space, or be `wr`.
- A keyword another plugin already uses is refused (`f` belongs to File Search).

> [!WARNING]
> After any change to the table, type **`wr`**: it registers the new keywords, lists them
> and flags the ones that do not work.

## Development

Requires [Rust](https://rustup.rs) (toolchain and WASM target install from
`rust-toolchain.toml`), [just](https://github.com/casey/just), `zip`,
[lefthook](https://github.com/evilmartians/lefthook) (`lefthook install` once:
formats, lints and tests before each commit).

| Command | Does |
| --- | --- |
| `just check` | Format check, `lint`, `test`. Runs in CI. |
| `just lint` | Clippy, warnings fail. |
| `just test` | Unit and parser tests, offline. |
| `just package` | Build `dist/wordreference.wox`. |
| `just install` | Package, then open it in Wox's installer (Linux, macOS). |
| `just canary` | Query the live site; fails if WordReference blocks us or changed its pages. |

### Try a change in Wox

1. Run Wox 2.5.2+.
2. `just install`, accept the prompt. To reinstall: bump `Version` in `plugin.json`, or uninstall first.
3. Configure a dictionary, then type `wr`.

- Windows: `just package`, then open `wox://install?path=<URL-encoded absolute path of dist/wordreference.wox>`.
- Without building: take the `wordreference.wox` artifact of the latest CI run (unzip GitHub's wrapper), same URL.
- Do not copy files into Wox's plugin folder: Wox does not reload them.

### When WordReference breaks

The canary workflow queries the site daily; GitHub emails on failure.

1. `just canary`: shows the failing probe (HTTP status = blocked or new bot challenge,
   unrecognized page = layout change, or missing translation).
2. Refresh the fixture, e.g.
   `curl -H "Cookie: nginx_wr_human=1" https://www.wordreference.com/enfr/cat > crates/wordreference/tests/fixtures/enfr-cat.html`.
3. `just check`, fix `crates/wordreference/src/lib.rs` until green, release.

- Bot challenge bypass: cookie `nginx_wr_human=1` (`COOKIE_HEADER` in `crates/wordreference/src/lib.rs`).
- Public repos: GitHub disables scheduled workflows after 60 days without activity. Re-enable the canary in the Actions tab when warned.

### Release

1. Bump `Version` in `plugin.json`, commit.
2. `git tag v<version> && git push origin v<version>`.

- The workflow checks tag = `plugin.json` version, runs the checks, publishes `wordreference.wox` on the GitHub release.
- The Wox store picks it up from `releases/latest/download/wordreference.wox` within a few hours.
  Listing it needs a public repository and a screenshot.

## Disclaimer

Not affiliated with or endorsed by WordReference.com. Reads public pages, one word at a
time, only on request, for modest personal use. All dictionary content belongs to
WordReference.com and its licensors.

## License

MIT
