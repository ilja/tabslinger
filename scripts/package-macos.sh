#!/bin/sh
set -eu

profile=release
cargo_flags=--release
if [ "$#" -eq 0 ]; then
  :
elif [ "$#" -eq 1 ] && [ "$1" = "--debug" ]; then
  profile=debug
  cargo_flags=
elif [ "$#" -eq 1 ] && [ "$1" = "--release" ]; then
  :
else
  echo "usage: $0 [--release|--debug]" >&2
  exit 2
fi

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
bundle="$repository_root/target/package/TabSlinger.app"
contents="$bundle/Contents"

cd "$repository_root"
if ! xcrun --find actool >/dev/null 2>&1; then
  echo "Packaging requires Xcode with actool available through xcrun." >&2
  exit 1
fi
cargo build --locked -p tabslinger $cargo_flags
rm -rf "$bundle"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "target/$profile/tabslinger" "$contents/MacOS/TabSlinger"
cp packaging/Info.plist "$contents/Info.plist"
# The bundled fonts are compiled into the executable; their licenses ship beside it.
cp crates/tabslinger-ui/fonts/*-OFL.txt "$contents/Resources/"
# The icon document holds a light and a dark version; macOS picks one.
xcrun actool packaging/AppIcon.icon --compile "$contents/Resources" \
  --platform macosx --minimum-deployment-target 13.0 --app-icon AppIcon \
  --output-partial-info-plist "$repository_root/target/package/icon-info.plist"
chmod +x "$contents/MacOS/TabSlinger"
codesign --force --deep --sign - "$bundle"
codesign --verify --deep --strict "$bundle"

echo "$bundle"
