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

Layout state is **global** on the daemon (`wm.layout`), not per-workspace.
`ApplyLayout` sets that global layout. The optional `workspace` field is
accepted and range-checked; it does not switch workspace or store a
per-workspace layout yet. Session restore persists the global layout string.

## Applying Layouts

### Keybinding

`Ctrl+Space L` → type the layout file name (without `.toml`) → Enter.

### CLI

```bash
desktop-tui layout apply master
desktop-tui layout apply vertical
```

There is no `--workspace` flag yet; omit it from scripts.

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
