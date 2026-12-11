# Wox.Plugin.WordReference

A [Wox](https://github.com/Wox-launcher/Wox) plugin that translates words with the
[WordReference](https://www.wordreference.com) dictionaries.

Map your own keywords to dictionaries in **Settings → Plugins → WordReference**, for example:

| Keyword | Dictionary | Then type |
| --- | --- | --- |
| `wre` | English → French | `wre cat` |
| `wrf` | French → English | `wrf chat` |

After changing the table, type `wr` once: it registers the new keywords, lists them
and flags the ones that do not work, such as a keyword another plugin already uses
(`f` belongs to File Search). Each translation is a
result: Enter opens the entry on WordReference; the action panel copies it or opens
the forum discussions about the word. The preview shows the whole entry: its other
translations, the examples and, for Chinese and Japanese, the reading (pinyin,
hiragana) and the traditional Chinese spelling.

42 bilingual dictionaries are available. Most pair a language with English; a few
pair Spanish, French, Italian, German and Portuguese directly (there is no
German → French, for example).

The plugin is a sandboxed WASM plugin: it can only reach `www.wordreference.com`.
It requires Wox 2.5.2 or later, the first version that runs WASM plugins.

## How it is built

A Python plugin is a script that Wox runs as is. This one is Rust compiled to
WebAssembly, so it ships as a `.wox` file: a zip that Wox installs, containing

- `plugin.wasm`: the compiled code,
- `plugin.json`: the manifest (id, version, keyword `wr`, network permission, settings table),
- `lang/`: the interface strings, one file per Wox language,
- `assets/logo.png`: the logo.

The repository holds two crates:

| Path | Does |
| --- | --- |
| `crates/wordreference` | Builds WordReference URLs and parses its pages. No Wox dependency. Also holds the `canary` binary. |
| `plugin` | The Wox side: settings table, runtime keywords, results and their preview. |

`crates/wordreference/tests/fixtures` holds real WordReference pages, so the parser
tests run offline.

## Development

Requires [Rust](https://rustup.rs) (the toolchain and the WASM target install
themselves from `rust-toolchain.toml`), [just](https://github.com/casey/just), `zip`
and [lefthook](https://github.com/evilmartians/lefthook): run `lefthook install` once.
Before each commit, the hook formats the code, then runs `just lint` and `just test`.

| Command | Does |
| --- | --- |
| `just check` | Format check, then `lint` and `test`. Runs in CI. |
| `just lint` | Clippy; warnings fail. |
| `just test` | Unit and parser tests, offline. |
| `just package` | Build `dist/wordreference.wox`. |
| `just install` | Package, then open it in the running Wox's installer (Linux, macOS). |
| `just canary` | Query the live site; fails if WordReference blocks us or changed its pages. |

### Try a change in Wox

1. Run Wox 2.5.2 or later.
2. `just install` and accept the install prompt. To reinstall after a change, bump
   `Version` in `plugin.json` first, or uninstall the plugin in Wox.
3. Add a keyword and a dictionary in the plugin settings, then type `wr` to check it.

Without `just install` (Windows): run `just package`, then open the URL
`wox://install?path=<absolute path of dist/wordreference.wox, URL-encoded>`.
Without building: download the `wordreference.wox` artifact of the latest CI run
(GitHub wraps it in a zip: extract it first), then open the same URL.
Do not copy files into Wox's plugin folder: Wox does not reload them.

### When WordReference breaks

The canary workflow queries the site every morning and GitHub emails you when it
fails. To fix:

1. `just canary` shows which probe fails: an HTTP status (blocked, or a new bot
   challenge), an unrecognized page (layout change), or a missing translation.
2. Save the current page as a fixture, for example
   `curl -H "Cookie: nginx_wr_human=1" https://www.wordreference.com/enfr/cat > crates/wordreference/tests/fixtures/enfr-cat.html`.
3. Run `just check`, adapt `crates/wordreference/src/lib.rs` until the tests pass,
   then release.

Once the repository is public, GitHub disables scheduled workflows after 60 days
without activity: re-enable the canary in the Actions tab when GitHub warns you.

The bot challenge is bypassed by sending the cookie `nginx_wr_human=1`
(`COOKIE_HEADER` in `crates/wordreference/src/lib.rs`).

### Release

1. Bump `Version` in `plugin.json` and commit.
2. `git tag v<version> && git push origin v<version>`.

The release workflow checks that the tag matches `plugin.json`, runs the checks
and publishes `wordreference.wox` on the GitHub release. Once the plugin is in the
Wox store, the store picks the new version up from
`releases/latest/download/wordreference.wox` within a few hours. Listing it there
needs a public repository and a screenshot.

## Disclaimer

This project is not affiliated with or endorsed by WordReference.com. It reads
WordReference's public pages, one word at a time and only when you ask, for modest
personal use. All dictionary content belongs to WordReference.com and its licensors.

## License

MIT
