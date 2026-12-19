# Layouts Guide

Desktop_TUI supports declarative layout files to organize your workspace with predefined tiling modes and optional panes.

## Layout Files

Layout files are stored in `~/.config/desktop-tui/layouts/` as TOML files.

### Basic Layout (Tiling Mode Only)

The simplest layout specifies only the tiling mode:

```toml
layout = "vsplit"
```

**Supported layouts:**
- `single` — Single pane, no splits
- `vsplit` (or `vertical`) — Vertical split (two panes left/right)
- `hsplit` (or `horizontal`) — Horizontal split (two panes top/bottom)
- `monocle` — Full-screen pane with hidden others
- `master` — Master/detail layout (larger left pane)

### Layout with Panes

You can declare panes to be spawned automatically when the layout is applied:

```toml
layout = "vsplit"
workspace = 0  # Optional: apply to workspace 0

[[panes]]
command = "bash"

[[panes]]
command = "bash"
title = "editor"
```

Each pane supports:
- `command` (required) — The command to run (e.g. `bash`, `nvim`, `htop`)
- `args` (optional) — Command arguments as a list
- `title` (optional) — Custom window title (defaults to command name)

### Example: Development Layout

```toml
layout = "vsplit"

[[panes]]
command = "bash"
title = "shell"

[[panes]]
command = "bash"
args = ["-lc", "nvim"]
title = "editor"
```

## Applying Layouts

Apply a layout using the prefix key:

1. Press `Ctrl+Space` to enter prefix mode
2. Press `L` to open layout selection
3. Type the layout name (e.g. `dev`) and press Enter

Or use the CLI:

```bash
desktop-tui layout apply dev
```

### Behavior

- **Without panes:** Only the tiling mode is applied. Existing windows are rearranged.
- **With panes:** 
  - If the workspace has fewer windows than declared panes, new windows are launched to reach the pane count
  - If the workspace already has enough windows, the layout is applied without launching new ones
  - Maximum 6 panes per layout

## Limitations

- Panes are launched sequentially; they may not fill in the exact tiling positions immediately
- Commands must be available in `$PATH` or specified as absolute paths
- GUI applications may not display correctly in a TTY environment
