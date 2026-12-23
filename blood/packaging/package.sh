#!/bin/sh
# Builds the Blood app as a signed bundle in target/package.
#
#     blood/packaging/package.sh [--release|--debug]
#
# A release is built twice: the first program is used offscreen by train.sh, and the second is
# made for what that showed to be hot. A debug bundle is built once, without it.
#
# Until the Blood app replaces the Rust one its name and identifier differ, so that both can be
# installed. The identifier and the version come from mcp/app_identity.blood.
set -eu

mode=release
if [ "$#" -eq 0 ]; then
  :
elif [ "$#" -eq 1 ] && [ "$1" = "--debug" ]; then
  mode=debug
elif [ "$#" -eq 1 ] && [ "$1" = "--release" ]; then
  :
else
  echo "usage: $0 [--release|--debug]" >&2
  exit 2
fi

name="TabSlinger Blood"
# Not `TabSlinger`: install-macos.sh takes a process of that name for the Rust app.
executable=TabSlingerBlood
# What the compiler's own runtime and shaders are built for.
MACOSX_DEPLOYMENT_TARGET=15.0
export MACOSX_DEPLOYMENT_TARGET

packaging=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
workspace=$(dirname -- "$packaging")
repository_root=$(dirname -- "$workspace")
output="$repository_root/target/package"
work="$output/blood"
bundle="$output/$name.app"
contents="$bundle/Contents"
resources="$contents/Resources"

if ! xcrun --find actool >/dev/null 2>&1; then
  echo "Packaging requires Xcode with actool available through xcrun." >&2
  exit 1
fi
PATH="$PATH:$HOME/.blood/bin"
if ! command -v blood >/dev/null 2>&1; then
  echo "Packaging requires the Blood compiler on PATH or in ~/.blood/bin." >&2
  exit 1
fi

identity() { sed -n "s/^pub const $1: str = \"\\(.*\\)\"\$/\\1/p" "$workspace/mcp/app_identity.blood"; }
identifier=$(identity APP_ID)
version=$(identity APP_VERSION)
if [ -z "$identifier" ] || [ -z "$version" ]; then
  echo "mcp/app_identity.blood has no APP_ID or no APP_VERSION." >&2
  exit 1
fi
commit=$(git -C "$repository_root" rev-parse --short=10 HEAD 2>/dev/null) || commit=unknown

cd "$workspace"
rm -rf "$work" "$bundle"
mkdir -p "$work" "$contents/MacOS" "$resources"
if [ "$mode" = debug ]; then
  blood build --dev app.main -o "$work/app"
else
  # The profile only fits a build with the same --lto.
  blood build --lto thin --pgo "generate=$work/counts" app.main -o "$work/training-app"
  "$packaging/train.sh" "$work/training-app" "$work"
  xcrun llvm-profdata merge -o "$work/app.profdata" "$work"/counts/*.profraw
  # The compiler counts the functions that the training left out; that is no fault.
  blood build --lto thin --pgo "use=$work/app.profdata" app.main -o "$work/app"
fi
cp "$work/app" "$contents/MacOS/$executable"
chmod +x "$contents/MacOS/$executable"

# The themes are compiled into the executable. The fonts' licences ship beside them.
cp kit/fonts/*.ttf kit/fonts/*-OFL.txt "$resources/"
cp app/assets/*.otf app/assets/*.png app/assets/*-OFL.txt "$resources/"
# The About box and `--version` read it.
echo "$commit" > "$resources/commit.txt"

plist="$contents/Info.plist"
cp "$packaging/Info.plist" "$plist"
plutil -insert CFBundleDisplayName -string "$name" "$plist"
plutil -insert CFBundleName -string "$name" "$plist"
plutil -insert CFBundleExecutable -string "$executable" "$plist"
plutil -insert CFBundleIdentifier -string "$identifier" "$plist"
plutil -insert CFBundleShortVersionString -string "$version" "$plist"
plutil -insert TabSlingerCommit -string "$commit" "$plist"
plutil -insert LSMinimumSystemVersion -string "$MACOSX_DEPLOYMENT_TARGET" "$plist"

# The icon document holds a light and a dark version; macOS picks one.
xcrun actool "$repository_root/packaging/AppIcon.icon" --compile "$resources" \
  --platform macosx --minimum-deployment-target "$MACOSX_DEPLOYMENT_TARGET" --app-icon AppIcon \
  --output-partial-info-plist "$work/icon-info.plist" > "$work/actool.log" || {
  cat "$work/actool.log" >&2
  exit 1
}
codesign --force --deep --sign - "$bundle"
"$packaging/check-bundle.sh" "$bundle"

echo "$bundle"
