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
cargo build --locked -p tabslinger $cargo_flags
rm -rf "$bundle"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "target/$profile/tabslinger" "$contents/MacOS/TabSlinger"
cp packaging/Info.plist "$contents/Info.plist"
# The bundled fonts are compiled into the executable; their licenses ship beside it.
cp crates/tabslinger-ui/fonts/*-OFL.txt "$contents/Resources/"
chmod +x "$contents/MacOS/TabSlinger"
codesign --force --deep --sign - "$bundle"
codesign --verify --deep --strict "$bundle"

echo "$bundle"
