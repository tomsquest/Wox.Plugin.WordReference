# Format, lint and test, as the pre-commit hook and CI do.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
