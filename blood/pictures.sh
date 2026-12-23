#!/bin/sh
# Compares pictures of every scene of the app with the approved ones. No window opens.
#
#     blood/pictures.sh [--open]              compares, and writes target/pictures/index.html
#     blood/pictures.sh --approve [NAME...]   takes the new pictures of the last run as approved
#
# The status is 1 when a scene looks different, is new or is gone. On another macOS or GPU than that
# of the approved pictures it says so and fails nothing.
set -eu

workspace=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$workspace"
PATH="$PATH:$HOME/.blood/bin"
out="$workspace/../target/pictures"
mkdir -p "$out/bin"
out=$(cd "$out" && pwd)

# The build goes to a new file: an older app does not know the flags, and would open its window.
build() {
  rm -f "$out/bin/$1"
  blood build "$1.main" -o "$out/bin/$1" > "$out/bin/$1.log" 2>&1 || { cat "$out/bin/$1.log" >&2; exit 2; }
}

case "${1-}" in
  --approve)
    shift
    build pictures
    exec "$out/bin/pictures" approve "$out" "$@"
    ;;
  "" | --open) ;;
  *)
    echo "usage: blood/pictures.sh [--open | --approve [NAME...]]" >&2
    exit 2
    ;;
esac

if [ "$(uname)" != Darwin ]; then
  echo "The pictures are drawn with Metal, so only on a Mac." >&2
  exit 2
fi
machine="macOS $(sw_vers -productVersion) ($(sw_vers -buildVersion)), $(sysctl -n machdep.cpu.brand_string)"
build app
build pictures
status=0
"$out/bin/pictures" check "$out/bin/app" "$out" "$machine" || status=$?
if [ "${1-}" = --open ] && [ "$status" != 2 ]; then
  open "$out/index.html"
fi
exit "$status"
