# Format, lint and test, as CI does.
check: lint test
    cargo fmt --all --check

# Clippy on every crate, target and feature; warnings fail.
lint:
    cargo clippy --workspace --all-targets --all-features --quiet -- -D warnings

test:
    cargo test --workspace --quiet

# Query the live site and fail if WordReference blocks us or changed its pages.
canary:
    cargo run --quiet -p wordreference --features canary --bin canary

# Build the WASM plugin and package it as dist/wordreference.wox, ready to install in Wox.
package:
    cargo build --release --target wasm32-wasip1 -p wox-plugin-wordreference
    rm -rf dist && mkdir -p dist/wordreference/assets
    cp target/wasm32-wasip1/release/wox_plugin_wordreference.wasm dist/wordreference/plugin.wasm
    cp -r plugin.json lang dist/wordreference/
    cp assets/logo.png dist/wordreference/assets/
    cd dist/wordreference && zip -q -r ../wordreference.wox .

# Package, then open the .wox in the running Wox's installer (Linux and macOS).
install: package
    {{ if os() == "macos" { "open" } else { "xdg-open" } }} "wox://install?path={{ encode_uri_component(justfile_directory() / "dist/wordreference.wox") }}"
