# TabSlinger

Guitar tablature editor with built-in MCP tools. Written in [Blood](https://blood-lang.org).

[Try the interactive website](https://ilja.github.io/tabslinger/)

![TabSlinger window showing guitar tablature, the bend curve editor and the technique palette](site/src/app.webp)

- **Transcribe at keyboard speed:** Type frets directly with standard notation kept in sync, bend curves, harmonics, slides, rasgueados and playability checks.
- **Work with an AI agent:** Connect Claude Code, Codex or any MCP client over a private local socket (49 tools, selective undo that never reverts your edits).
- **Practise and export:** Loop any section, adjust tempo to learn parts on your guitar, and export to PDF, WAV or versioned JSON.

## Install

Requires an Apple silicon Mac with macOS 15 or later.

```sh
brew install --cask ilja/tap/tabslinger
```

Or download [TabSlinger-mac-arm64.dmg](https://github.com/ilja/tabslinger/releases/latest/download/TabSlinger-mac-arm64.dmg) directly.

Apple has not notarised TabSlinger. The Homebrew cask removes the quarantine mark automatically; for a direct DMG download, allow it once in **System Settings → Privacy & Security → Open Anyway**, or build it yourself.

## Connect an MCP client

Point your MCP client at the bundled binary (connects to the open app over a local socket; no network port):

```sh
/Applications/TabSlinger.app/Contents/MacOS/TabSlinger mcp
```

## Build it yourself

Requires Xcode (for `actool`), [just](https://github.com/casey/just) and [Blood](https://blood-lang.org).

```sh
git clone https://github.com/ilja/tabslinger.git
cd tabslinger
just install
```

This builds TabSlinger and installs it in `/Applications`. Run `just` to see the other recipes (`just qa`, `just dmg`, `just deploy-site`).

## Licence

[MIT](LICENSE)
