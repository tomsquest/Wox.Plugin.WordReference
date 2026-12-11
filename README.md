# Wox.Plugin.WordReference

A [Wox](https://github.com/Wox-launcher/Wox) plugin that translates words with the
[WordReference](https://www.wordreference.com) dictionaries.

Map your own keywords to dictionaries in **Settings → Plugins → WordReference**, for example:

| Keyword | Dictionary | Then type |
| --- | --- | --- |
| `wre` | English → French | `wre cat` |
| `wrf` | French → English | `wrf chat` |

`wr` lists your keywords and flags the ones that do not work, such as a keyword
another plugin already uses (`f` belongs to File Search). Each translation is a
result: Enter opens the entry on WordReference, the action panel copies it.

The plugin is a sandboxed WASM plugin: it can only reach `www.wordreference.com`.

## Development

Requires [Rust](https://rustup.rs), [just](https://github.com/casey/just) and
[lefthook](https://github.com/evilmartians/lefthook) (`lefthook install` once).

| Command | Does |
| --- | --- |
| `just check` | Format check, clippy, tests (also run before each commit and in CI) |
| `just package` | Build `dist/wordreference.wox` |
| `just canary` | Query the live site; fails if WordReference blocks us or changed its pages |

The canary also runs daily in GitHub Actions.

## Disclaimer

This project is not affiliated with or endorsed by WordReference.com. It reads
WordReference's public pages, one word at a time and only when you ask, for modest
personal use. All dictionary content belongs to WordReference.com and its licensors.

## License

MIT
