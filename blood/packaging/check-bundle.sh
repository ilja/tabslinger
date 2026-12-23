#!/bin/sh
# Checks that a bundle is whole, signed and at home on another machine.
#
#     blood/packaging/check-bundle.sh APP
set -eu

[ "$#" -eq 1 ] || { echo "usage: $0 APP" >&2; exit 2; }
bundle=$(CDPATH= cd -- "$1" && pwd)
plist="$bundle/Contents/Info.plist"

fail() {
  echo "$bundle: $1" >&2
  exit 1
}
info() { plutil -extract "$1" raw -o - "$plist"; }

codesign --verify --deep --strict "$bundle"
plutil -lint -s "$plist"
program="$bundle/Contents/MacOS/$(info CFBundleExecutable)"
[ -x "$program" ] || fail "no executable"

libraries=$(otool -L "$program" | sed '1d; s/^[[:space:]]*//; s/ (.*//' | grep -Ev '^(/System/Library|/usr/lib)/' || true)
[ -z "$libraries" ] || fail "libraries that are not of the system: $libraries"

least=$(vtool -show-build "$program" | awk '$1 == "minos" { print $2 }')
[ "$least" = "$(info LSMinimumSystemVersion)" ] || fail "the program needs macOS $least, Info.plist says $(info LSMinimumSystemVersion)"

# Of the whole file, not only the sections that `strings` looks in by itself.
paths=$(strings -a "$program" | grep -E '/(Users|home|private|tmp|opt|Volumes)/[[:alnum:]._-]' | head -5 || true)
[ -z "$paths" ] || fail "paths of the machine that built it: $paths"

# From a folder without fonts, as Finder and agents start it.
cd /
shown=$("$program" --version)
expected="tabslinger $(info CFBundleShortVersionString) ($(info TabSlingerCommit))"
[ "$shown" = "$expected" ] || fail "--version says '$shown', Info.plist '$expected'"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/tabslinger-check.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
# A program with a window tells Launch Services of the bundle it runs in, so the picture is taken by
# a copy that is no bundle.
mkdir "$scratch/Contents"
cp -R "$bundle/Contents/MacOS" "$bundle/Contents/Resources" "$scratch/Contents/"
"$scratch/Contents/MacOS/$(basename "$program")" --snap "$scratch/window.png" || fail "no picture of the window"
[ -s "$scratch/window.png" ] || fail "no picture of the window"
