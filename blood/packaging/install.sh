#!/bin/sh
# Builds the app and puts it in the Applications folder. The app before it is kept beside it.
#
#     blood/packaging/install.sh
set -eu

packaging=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$packaging/../.." && pwd)
applications=${TABSLINGER_APPLICATIONS_DIR:-/Applications}
destination="$applications/TabSlinger.app"
bundle="$repository_root/target/package/TabSlinger.app"

# The app with a song open. The `mcp` connections of agents have the same name; they hold no
# song and run on from the previous app.
app_is_running() {
  for pid in $(pgrep -x TabSlinger); do
    case "$(ps -o args= -p "$pid")" in
      *" mcp" | "") ;;
      *) return 0 ;;
    esac
  done
  return 1
}

if [ ! -d "$applications" ] || [ ! -w "$applications" ]; then
  echo "Applications directory is not writable: $applications" >&2
  exit 1
fi
if [ -L "$destination" ]; then
  echo "Refusing to replace a symlink: $destination" >&2
  exit 1
fi
if app_is_running; then
  echo "Save your work and quit TabSlinger before installing." >&2
  exit 1
fi

"$packaging/package.sh" --release

stage=$(mktemp -d "$applications/.tabslinger-stage.XXXXXX")
backup=
old_moved=no
new_moved=no
installed=no
cleanup() {
  if [ "$installed" != yes ] && [ "$new_moved" = yes ]; then
    rm -rf "$destination"
  fi
  if [ "$installed" != yes ] && [ "$old_moved" = yes ]; then
    mv "$backup/TabSlinger.app" "$destination" || echo "Restore the previous app from $backup" >&2
  fi
  rm -rf "$stage"
  if [ -n "$backup" ] && [ "$installed" != yes ]; then
    rmdir "$backup" 2>/dev/null || true
  fi
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

ditto "$bundle" "$stage/TabSlinger.app"
codesign --verify --deep --strict "$stage/TabSlinger.app"
if [ ! -x "$stage/TabSlinger.app/Contents/MacOS/TabSlinger" ]; then
  echo "Packaged application has no executable." >&2
  exit 1
fi
if app_is_running; then
  echo "Save your work and quit TabSlinger before installing." >&2
  exit 1
fi
if [ -L "$destination" ]; then
  echo "Refusing to replace a symlink: $destination" >&2
  exit 1
fi
if [ -e "$destination" ]; then
  backup=$(mktemp -d "$applications/.tabslinger-backup.XXXXXX")
  mv "$destination" "$backup/TabSlinger.app"
  old_moved=yes
fi
if [ -e "$destination" ] || [ -L "$destination" ]; then
  echo "Destination appeared unexpectedly during install: $destination" >&2
  exit 1
fi
mv "$stage/TabSlinger.app" "$destination"
new_moved=yes
codesign --verify --deep --strict "$destination"
installed=yes
printf 'Installed: %s\n' "$destination"
if [ "$old_moved" = yes ]; then
  printf 'Previous app: %s\n' "$backup/TabSlinger.app"
fi
