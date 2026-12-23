# Language

TabSlinger is written in [Blood](https://blood-lang.org), version 0.0.21. Load the `blood` skill before you read or write `.blood` files. The last Rust version is at the git tag `rust-final`.

# Architecture

**Functional core, imperative shell:** Keep domain decisions and state transitions in `blood/core`, and those of the player in `blood/sound`, as deterministic functions or state methods that accept values and return edits, requests, or outcomes. `core` depends on no UI, network, or runtime package. Keep the window, filesystem, MCP transport, and timer effects in the imperative shell (`blood/app`, `blood/kit`, `blood/speakers`). Apply this incrementally; do not add abstractions or move code solely to enforce the pattern.

**One command set:** A keyboard or mouse action and an MCP tool call run the same editing command from `core`. The UI turns the cursor into an address before it calls a command.

# Design

Read `.plans/design/decisions.md` before a design choice; it points to the editing model, the MCP design and the mockups.

# Dependencies

Use only the packages that come with Blood. Add one only when both hold: we use it for its main purpose, and writing that part ourselves would take more than a few lines. Add it in the change that first uses it.

# Checks

Run `just install-hooks` once per clone. Before a commit, run `just qa` (and `just test-packaging` when touching `blood/packaging/`). Run one `blood` command at a time in a checkout.

`just qa` compares the app with approved pictures. When a change in looks is meant, open `target/pictures/index.html`, then run `blood/pictures.sh --approve`. When a change of recorded results is meant (`*/golden/`, tests named "… as recorded"), run `blood/goldens.sh [NAME...]` and read the diff.

| Rule | Enforced by |
|---|---|
| Follow the lint's advice, or give the reason in `blood/blood-lint.json`. | `blood/check.sh` |
| Every scene looks as approved. | `blood/pictures.sh`, on the Mac that approved them. |
| Commit only code that checks. | `.githooks/pre-commit`, after `just install-hooks`. |
| Mark functions, constants and types `priv`. Leave a method and its type bare only when another file uses them, and `pub` when another package does. | Judgment. No check. |
| Colours come from the palette of `blood/kit`. | Judgment. No check. |
| View spacing comes from `kit.SPACE_*` or a named constant. | Judgment. No check. |
| Domain decisions live in `blood/core` (see Architecture). | Judgment. No check. |
| Visual alignment (whole points, shared header lines) | Judgment. Check with `--snap out.png --scene NAME --scale 1`. No check. |
| Clicks, focus, menus, panels and full screen work in a real window. | Judgment. Offscreen tests do not see AppKit; ask before opening a window. |
