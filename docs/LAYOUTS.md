# Layouts — Declarative Window Tiling

Desktop TUI supports declarative layout presets as TOML files under
`~/.config/desktop-tui/layouts/`. Apply them by name via keybinding or CLI.

## Layout Schema

```toml
layout = "master" | "vsplit" | "hsplit" | "monocle" | "single"
# aliases: "vertical" → vsplit, "horizontal" → hsplit
workspace = 0  # optional; currently only used as an in-range check
```

**`layout`** (required):

- `"master"` — focused pane ~60% left; remaining panes stack on the right
- `"vsplit"` / `"vertical"` — equal-width columns
- `"hsplit"` / `"horizontal"` — equal-height rows
- `"monocle"` — focused pane full-bleed
- `"single"` — one pane

Layout state is **per-workspace** on the daemon. Each workspace has its own layout
stored in `workspace_layouts`. `ApplyLayout` applies a layout to the specified
workspace (or active workspace if `workspace` is omitted). Session restore
persists per-workspace layouts in `workspace_layouts`.

## Applying Layouts

### Keybinding

`Ctrl+Space L` → type the layout file name (without `.toml`) → Enter.

### CLI

```bash
desktop-tui layout apply master
desktop-tui layout apply vertical
desktop-tui layout apply master --workspace 0
desktop-tui layout apply hsplit --workspace 2
```

The optional `--workspace N` flag applies the layout to workspace N (0-based).
If omitted, the layout is applied to the active workspace.

## Examples

Copy from `docs/example-layouts/` into `~/.config/desktop-tui/layouts/`:

- `master.toml`
- `vertical.toml` (`layout = "vertical"` alias for vsplit)
- `horizontal.toml` (`layout = "horizontal"` alias for hsplit)
- `monocle.toml`

## Persistence

Applied layouts are kept across spawn/close while the layout is `monocle` or
`master`. Auto `single` / `vsplit` / `hsplit` still follow tiled window count.
Session restore writes the layout string into `session.json`.
