#!/bin/sh
# Bumps APP_VERSION, refreshes goldens, verifies, builds the release DMG, tags, pushes, and
# creates a GitHub Release.
#
#     blood/packaging/release.sh <version>
set -eu

if [ "$#" -ne 1 ]; then
  echo "usage: $0 <version>" >&2
  exit 2
fi

version=$1
case "$version" in
  [0-9]*.[0-9]*.[0-9]*)
    if ! printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
      echo "Invalid version (expected X.Y.Z): $version" >&2
      exit 2
    fi
    ;;
  *)
    echo "Invalid version (expected X.Y.Z): $version" >&2
    exit 2
    ;;
esac

packaging=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
workspace=$(dirname -- "$packaging")
repository_root=$(dirname -- "$workspace")
identity="$workspace/mcp/app_identity.blood"
tag="v$version"

cd "$repository_root"

branch=$(git branch --show-current)
if [ "$branch" != "master" ]; then
  echo "Releases must be cut from master (current branch: $branch)." >&2
  exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
  echo "Working tree is not clean. Commit or stash changes before releasing." >&2
  exit 1
fi
if git rev-parse -q --verify "refs/tags/$tag" >/dev/null 2>&1; then
  echo "Tag already exists locally: $tag" >&2
  exit 1
fi
if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
  echo "Tag already exists on origin: $tag" >&2
  exit 1
fi
if ! command -v gh >/dev/null 2>&1; then
  echo "Releasing requires the GitHub CLI (gh)." >&2
  exit 1
fi
gh auth status >/dev/null

python3 - "$identity" "$version" <<'PY'
import re, sys
path, version = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
updated, count = re.subn(
    r'^(pub const APP_VERSION: str = ")[^"]+(")$',
    rf'\g<1>{version}\g<2>',
    text,
    flags=re.MULTILINE,
)
if count != 1:
    raise SystemExit(f"Could not update APP_VERSION in {path}")
open(path, "w", encoding="utf-8").write(updated)
PY

"$workspace/goldens.sh"
"$workspace/pictures.sh" || true
"$workspace/pictures.sh" --approve about
"$workspace/check.sh"
if [ "${TABSLINGER_SKIP_PACKAGING_TESTS:-0}" != "1" ]; then
  python3 -m unittest discover -s blood/packaging/tests
fi

"$packaging/package.sh" --release
dmg=$("$packaging/dmg.sh" --existing)

if [ -n "$(git status --porcelain)" ]; then
  git add -u
  git commit -m "Release $tag"
fi

git tag -a "$tag" -m "Release $tag"
git push origin master "$tag"
gh release create "$tag" "$dmg" --title "TabSlinger $version" --generate-notes
"$packaging/update-homebrew-tap.sh" "$version" "$dmg"
