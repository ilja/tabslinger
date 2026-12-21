# Architecture

**Functional core, imperative shell:** Keep domain decisions and state transitions in `crates/tabslinger-core`, as deterministic functions or state methods that accept values and return edits, requests, or outcomes. `tabslinger-core` depends on no UI, network, or runtime crate. Keep Rune UI, filesystem, MCP transport, and timer effects in the imperative shell (`crates/tabslinger-ui`, `crates/app`). Apply this incrementally; do not add abstractions or move code solely to enforce the pattern.

**One command set:** A keyboard or mouse action and an MCP tool call run the same editing command from `tabslinger-core`. The UI turns the cursor into an address before it calls a command.

# Design

Read `.plans/design/decisions.md` before a design choice; it points to the editing model, the MCP design and the mockups.

# Rune Dependencies

Never introduce GPUI dependencies anywhere in `Cargo.toml` or `Cargo.lock`.

# Crates

Add a crate only when both hold: we use it for its main purpose, and writing that part ourselves would take more than a few lines. A crate that is mostly for something else stays out, even if one corner of it fits. Add it in the change that first uses it.

# Rules and their enforcers

Run `just install-hooks` once per clone. Before a commit, run `just qa` (and `just test-packaging` when touching `scripts/` or `packaging/`).

| Rule | Enforced by |
|---|---|
| Silence a lint with `#[expect(lint, reason = "...")]`, never `#[allow]`. | `[workspace.lints.clippy] allow_attributes = "deny"`. A stale `#[expect]` fails. |
| Every dependency in a `Cargo.toml` is used. | `[workspace.lints.cargo] unused_dependencies = "deny"`. |
| Commit only `cargo fmt`-clean code. | `.githooks/pre-commit`, after `just install-hooks`. |
| Colours come from the rune-kit palette (the kit from `tabslinger_kit`). | `clippy.toml` rejects colour constructors (`rune::color::hex`, `oklch`, `Color::p3`, `Hsv::to_color`, ...). A `Color { .. }` literal is not checked. |
| View spacing comes from `tabslinger_ui::SPACE_*` or a named constant. | Judgment. No check. |
| Domain decisions live in `crates/tabslinger-core` (see Architecture). | Judgment. No check. |
| Visual alignment (whole pixels, shared header lines) | Judgment. Check renders at 1x with `tabslinger --snap out.png`. No check. |
