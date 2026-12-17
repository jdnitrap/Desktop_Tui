# Lab Test Results

**Date:** 2026-12-17 (updated after `974ea42`)  
**Container:** dtui-lab  
**Binary:** `/repo/target/debug/desktop-tui`

## Summary

| Marker | Script | Status |
|--------|--------|--------|
| SMOKE_IPC_OK | smoke-ipc.sh | PASS |
| LAYOUT_FILE_OK | layout-file-ok-inner.sh | PASS (3 windows → hsplit; ApplyLayout master/monocle) |
| FLOAT_OK | float-ok-inner.sh | PASS |
| FLOAT_HIT_OK | float-hit-ok-inner.sh | PASS |
| RESTORE_TITLE_OK | restore-title-ok-inner.sh | PASS |
| RESTORE_CWD_OK | restore-cwd-ok-inner.sh | PASS |
| RULES_OK | rules-ok-inner.sh | PASS |
| MULTICLIENT_OK | multiclient-ok.sh | PASS (prior) |
| MASTER_OK / MONOCLE_OK / SCRATCH_OK / etc. | *-ok-inner.sh | PASS (prior wave) |

`cargo test --bin desktop-tui`: **71** ok at float-hit push.

## Notes

- Earlier layout-file failure (`expected vsplit, got hsplit`) was a bad assertion: `update_layout` uses HSplit for 3+ windows. Lab fixed; path load uses `Theme::config_dir()` (`~/.config/desktop-tui/layouts/`).
- `scripts/validate-terminal.sh` remains LOCKED (live ANSI dump-grid).
