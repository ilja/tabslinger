#!/bin/sh
# Updates Casks/tabslinger.rb in the Homebrew tap repository for a released DMG.
#
#     blood/packaging/update-homebrew-tap.sh <version> <dmg-path>
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <version> <dmg-path>" >&2
  exit 2
fi

version=$1
dmg=$2
tap_repo=${TABSLINGER_HOMEBREW_TAP_REPO:-git@github.com:ilja/homebrew-tap.git}

if [ ! -f "$dmg" ]; then
  echo "DMG not found: $dmg" >&2
  exit 1
fi

sha=$(shasum -a 256 "$dmg" | awk '{print $1}')
work=$(mktemp -d "${TMPDIR:-/tmp}/tabslinger-tap.XXXXXX")
trap 'rm -rf "$work"' EXIT

git clone --depth 1 "$tap_repo" "$work/tap" >/dev/null 2>&1
mkdir -p "$work/tap/Casks"

cat > "$work/tap/Casks/tabslinger.rb" <<EOF
cask "tabslinger" do
  version "$version"
  sha256 "$sha"

  url "https://github.com/ilja/tabslinger/releases/download/v#{version}/TabSlinger-mac-arm64.dmg"
  name "TabSlinger"
  desc "Guitar tablature editor with real-time modelled playback and MCP tools"
  homepage "https://ilja.github.io/tabslinger/"

  depends_on arch: :arm64
  depends_on macos: :sequoia

  app "TabSlinger.app"

  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/TabSlinger.app"]
  end

  uninstall quit: "dev.ilja.tabslinger"

  zap trash: [
    "~/Library/Application Support/dev.ilja.tabslinger",
    "~/Library/Preferences/dev.ilja.tabslinger.plist",
    "~/Library/Saved Application State/dev.ilja.tabslinger.savedState",
  ]
end
EOF

git -C "$work/tap" add Casks/tabslinger.rb
if [ -n "$(git -C "$work/tap" status --porcelain)" ]; then
  git -C "$work/tap" commit -m "tabslinger $version" >/dev/null
  git -C "$work/tap" push origin HEAD >/dev/null
fi
echo "Updated Homebrew cask tabslinger $version ($sha)"
