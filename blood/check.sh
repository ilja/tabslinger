#!/bin/sh
# Runs every check. It writes only to ignored folders.
#
#     blood/check.sh
#
# The compiler keeps what it has checked and tested in blood/.blood, so that a second run does
# only what a change calls for.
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
