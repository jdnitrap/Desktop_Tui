# Lab Test Results

**Date:** 2026-12-17  
**Test Suite:** Desktop_TUI Lab Tests (nixos-container)  
**Container:** dtui-lab (up)  
**Binary:** /repo/target/debug/desktop-tui (built)

## Test Summary

| # | Test | Status | Notes |
|----|------|--------|-------|
| 1 | smoke-ipc | **PASS** | SMOKE_IPC_OK |
| 2 | smoke-attach | **PASS** | SMOKE_ATTACH_OK |
| 3 | multiclient-ok | **PASS** | MULTICLIENT_OK |
| 4 | broadcast-ok-inner | **PASS** | BROADCAST_OK |
| 5 | float-ok-inner | **PASS** | FLOAT_OK |
| 6 | layout-file-ok-inner | **FAIL** | AssertionError: Expected vsplit, got hsplit (line 81) |
| 7 | master-ok-inner | **PASS** | MASTER_OK |
| 8 | monocle-ok-inner | **PASS** | MONOCLE_OK |
| 9 | reload-ok-inner | **PASS** | RELOAD_OK |
| 10 | rename-ok-inner | **PASS** | RENAME_OK |
| 11 | restore-cwd-ok-inner | **PASS** | RESTORE_CWD_OK |
| 12 | restore-title-ok-inner | **PASS** | RESTORE_TITLE_OK |
| 13 | rules-ok-inner | **PASS** | RULES_OK |
| 14 | scratch-ok-inner | **PASS** | SCRATCH_OK |
| 15 | session-ok-inner | **PASS** | SESSION_OK |

## Results Summary

- **Total Tests:** 15
- **Passed:** 14
- **Failed:** 1
- **Pass Rate:** 93.3%

## Failure Details

### layout-file-ok-inner (Test #6)

**Error:**
```
AssertionError: Expected vsplit, got hsplit
```

**Location:** lab/nixos-container/layout-file-ok-inner.sh (line 81)

**Issue Description:**
The test launches three bash windows in workspace 0 and expects the initial layout to be "vsplit". However, the actual layout returned by the state is "hsplit".

**Test Flow:**
1. Clean state and config directories
2. Create layout TOML files in `~/.config/desktop-tui/layouts/`
3. Start daemon
4. Launch 3 bash windows
5. Query initial layout via IPC socket — **Expected: vsplit, Got: hsplit**

**Impact:**
This suggests the default layout algorithm may have changed, or there's a configuration issue with how initial workspaces are laid out when multiple windows are added.

## Commands Run

All tests were executed using wrapper scripts inside the nixos-container:

```bash
# Smoke tests (have outer wrappers)
bash lab/nixos-container/smoke-ipc.sh
bash lab/nixos-container/smoke-attach.sh
bash lab/nixos-container/multiclient-ok.sh

# -ok-inner tests (run via container wrapper)
for test in broadcast float layout-file master monocle reload rename \
            restore-cwd restore-title rules scratch session; do
  sudo nixos-container run dtui-lab -- bash -lc \
    'sudo -u tester env XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/tester \
     BIN=/repo/target/debug/desktop-tui \
     /repo/lab/nixos-container/'${test}'-ok-inner.sh'
done
```

## Environment

- **Container Status:** up
- **Binary Location:** /repo/target/debug/desktop-tui
- **Binary Size:** 85.5 MB (built 2026-12-17 04:21)
- **Testing User:** tester
- **XDG_RUNTIME_DIR:** /run/user/1000
- **State Directory:** ~/.local/state/desktop-tui
- **Config Directory:** ~/.config/desktop-tui

## Recommendations

1. **Investigate layout-file failure:** Check if the default split layout (vsplit vs hsplit) has changed or if there's a configuration issue.
2. **Review layout initialization:** Verify that workspace 0 starts with the correct default layout.
3. **Check test expectations:** Confirm whether the test expectations are outdated or if there's a regression in the layout code.

## Test Features Covered

✓ IPC socket communication (smoke-ipc)  
✓ PTY attach/detach (smoke-attach)  
✓ Multi-client connections (multiclient-ok)  
✓ Broadcast feature toggle (broadcast-ok)  
✓ Floating window state (float-ok)  
✗ Layout file loading (layout-file-ok) — FAILED  
✓ Layout cycling: master (master-ok)  
✓ Layout cycling: monocle (monocle-ok)  
✓ Config reload (reload-ok)  
✓ Window rename (rename-ok)  
✓ CWD persistence (restore-cwd-ok)  
✓ Window title restoration (restore-title-ok)  
✓ Workspace rules (rules-ok)  
✓ Scratch workspace (scratch-ok)  
✓ Named sessions (session-ok)
