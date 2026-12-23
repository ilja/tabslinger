#!/bin/sh
# Takes what the app gives now into the recorded lists of the tests, in the files */golden/. Tests only
# compare with them; nothing else writes them.
#
#     blood/goldens.sh [NAME...]
#
# NAME is a list, such as core.GOLDEN_RUNS, or a package, such as mcp; without one it takes all. It says which
# file changed and how many entries. Look at `git diff` before you commit: the tests hold the app to it.
# The status is 1 when a test broke in another way, and nothing of that test is taken.
set -eu

workspace=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$workspace"
PATH="$PATH:$HOME/.blood/bin"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/blood-goldens.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

blood build goldens_writer.main -o "$scratch/writer" > "$scratch/build.log" 2>&1 || { cat "$scratch/build.log" >&2; exit 2; }
# These are the tests whose name ends so. They fail where something changed, and the report holds what.
blood --json test --show-output -k "as recorded" > "$scratch/report.json" 2> "$scratch/test.log" || true
if ! "$scratch/writer" "$scratch/report.json" "$@"; then
  cat "$scratch/test.log" >&2
  exit 1
fi
