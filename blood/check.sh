#!/bin/sh
# Runs every check of the Blood side. It writes only to ignored folders.
#
#     blood/check.sh
#
# The compiler keeps what it has checked and tested in blood/.blood, so that a second run does
# only what a change calls for. The goldens are made anew only when Rust, the oracle or a golden
# changed since they last agreed.
set -eu

workspace=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$workspace"
PATH="$PATH:$HOME/.blood/bin"
if ! command -v blood >/dev/null 2>&1; then
  echo "The Blood compiler is not on PATH nor in ~/.blood/bin." >&2
  exit 1
fi
scratch=$(mktemp -d "${TMPDIR:-/tmp}/blood-check.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

# What the goldens are made of, and the goldens.
golden_state() {
  {
    git ls-files -z --cached --others --exclude-standard -- ../crates ../Cargo.toml ../Cargo.lock oracle
    git grep -lz --untracked 'Written by `blood/oracle`' -- '*.blood'
  } | xargs -0 shasum -a 256 | shasum -a 256
}

check_goldens() {
  fresh="$workspace/.blood/goldens-agree"
  golden_state > "$scratch/state"
  if cmp -s "$scratch/state" "$fresh"; then
    return
  fi
  echo "goldens: asking Rust again"
  mkdir -p "$scratch/out/core" "$scratch/out/pdf"
  ORACLE_OUT="$scratch/out" cargo run --release --quiet --locked --manifest-path oracle/Cargo.toml --bin oracle
  ORACLE_OUT="$scratch/out" cargo run --release --quiet --locked --manifest-path oracle/Cargo.toml --bin pdf
  stale=$(cd "$scratch/out" && find . -name '*.blood' | while read -r file; do
    cmp -s "$file" "$workspace/$file" || echo "  ${file#./}"
  done)
  if [ -n "$stale" ]; then
    echo "Rust gives other goldens now. In blood/oracle: cargo run --release [--bin pdf]" >&2
    echo "$stale" >&2
    exit 1
  fi
  cp "$scratch/state" "$fresh"
}

blood check
# Its advice about the packages of the compiler would drown the rest; ours has to be followed, or a
# reason goes into blood-lint.json.
ours=$(sed -n '/members/,/]/p' workspace.blood | grep -o '"[^"]*"' | tr -d '"' | tr '-' '_' | paste -sd '|' -)
if ! blood lint > "$scratch/lint" 2>&1; then
  grep -v ': advice lint' "$scratch/lint" >&2
  exit 1
fi
if grep -E ": advice lint\\[[a-z_]+\\] \\(($ours)\\." "$scratch/lint" >&2; then
  exit 1
fi
echo "ok: lint"
blood test
if [ "$(uname)" = Darwin ]; then
  clang -std=c23 -fobjc-arc -Wall -Wextra -framework AppKit -o "$scratch/check_mac" kit/native/check_mac.m kit/native/kit_mac.m kit/native/print_mac.m
  "$scratch/check_mac"
  # Builds the app too.
  ./pictures.sh
else
  # `check` passes some code that `build` refuses.
  blood build app.main -o "$scratch/app"
fi
check_goldens
