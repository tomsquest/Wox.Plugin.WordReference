# Format, lint and test, as the pre-commit hook and CI do.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace

# Query the live site and fail if WordReference blocks us or changed its pages.
canary:
    cargo run --release -p wordreference --features canary --bin canary
