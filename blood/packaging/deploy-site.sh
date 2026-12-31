#!/bin/sh
# Builds site/dist/index.html and pushes it to the gh-pages branch for GitHub Pages.
#
#     blood/packaging/deploy-site.sh
set -eu

packaging=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$packaging/../.." && pwd)
site="$repository_root/site"
dist="$site/dist/index.html"

if [ ! -f "$site/build.mjs" ]; then
  echo "Site source not found: $site/build.mjs" >&2
  exit 1
fi

if [ ! -f "$site/dist/engine.wasm" ]; then
  "$site/build-engine.sh"
fi

(cd "$site" && bun build.mjs)

if [ ! -f "$dist" ]; then
  echo "Built site not found: $dist" >&2
  exit 1
fi

remote=$(git -C "$repository_root" remote get-url origin)
commit=$(git -C "$repository_root" rev-parse --short=10 HEAD 2>/dev/null || echo unknown)

stage=$(mktemp -d "${TMPDIR:-/tmp}/tabslinger-pages.XXXXXX")
trap 'rm -rf "$stage"' EXIT

cp "$dist" "$stage/index.html"
: > "$stage/.nojekyll"

git -C "$stage" init -b gh-pages >/dev/null
git -C "$stage" add index.html .nojekyll
git -C "$stage" commit -m "Deploy site from $commit" >/dev/null
git -C "$stage" push --force "$remote" gh-pages:gh-pages
echo "Deployed $dist to gh-pages ($remote)"
