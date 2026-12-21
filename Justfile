fmt:
    cargo fmt

install-hooks:
    git config core.hooksPath .githooks

fmt-check:
    cargo fmt --check

check:
    cargo check --workspace

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace

run:
    cargo run -p tabslinger

# Desktop (macOS)
release:
    cargo build --release -p tabslinger

bundle:
    ./scripts/package-macos.sh --release

bundle-debug:
    ./scripts/package-macos.sh --debug

install:
    ./scripts/install-macos.sh

test-packaging:
    python3 -m unittest discover -s scripts/tests

verify-no-gpui:
    @if grep -q '"gpui' Cargo.lock; then echo "ERROR: gpui found in Cargo.lock"; exit 1; else echo "OK: zero gpui crates in Cargo.lock"; fi

qa: fmt check clippy test verify-no-gpui
