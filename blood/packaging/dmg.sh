#!/bin/sh
# Builds a styled macOS DMG in target/package/TabSlinger-<version>-arm64.dmg.
#
#     blood/packaging/dmg.sh [--existing]
#
# By default, builds the release .app bundle first when missing. Pass --existing to require an
# already-built target/package/TabSlinger.app.
set -eu

require_existing=no
if [ "$#" -eq 0 ]; then
  :
elif [ "$#" -eq 1 ] && [ "$1" = "--existing" ]; then
  require_existing=yes
else
  echo "usage: $0 [--existing]" >&2
  exit 2
fi

packaging=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
workspace=$(dirname -- "$packaging")
repository_root=$(dirname -- "$workspace")
output="$repository_root/target/package"
bundle="$output/TabSlinger.app"

if [ ! -d "$bundle" ]; then
  if [ "$require_existing" = yes ]; then
    echo "Packaged app not found: $bundle" >&2
    exit 1
  fi
  "$packaging/package.sh" --release
fi

if ! command -v uvx >/dev/null 2>&1; then
  echo "DMG packaging requires uvx on PATH." >&2
  exit 1
fi

version=$(plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist" 2>/dev/null || true)
if [ -z "$version" ]; then
  version=$(sed -n 's/^pub const APP_VERSION: str = "\(.*\)"$/\1/p' "$workspace/mcp/app_identity.blood")
fi
if [ -z "$version" ]; then
  echo "Could not determine APP_VERSION." >&2
  exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/tabslinger-dmg.XXXXXX")
trap 'rm -rf "$work"' EXIT

uvx --from pillow python3 "$packaging/dmg_background.py" \
  --version "$version" \
  --fonts-dir "$workspace/kit/fonts" \
  --out-1x "$work/bg-1x.png" \
  --out-2x "$work/bg-2x.png"

tiffutil -cathidpicheck "$work/bg-1x.png" "$work/bg-2x.png" -out "$work/bg.tiff"

dmg="$output/TabSlinger-$version-arm64.dmg"
rm -f "$dmg"

uvx dmgbuild \
  -s "$packaging/dmg_settings.py" \
  -D "app=$bundle" \
  -D "background=$work/bg.tiff" \
  -D "icon=$bundle/Contents/Resources/AppIcon.icns" \
  "TabSlinger" \
  "$dmg"

hdiutil verify "$dmg" >/dev/null
echo "$dmg"
