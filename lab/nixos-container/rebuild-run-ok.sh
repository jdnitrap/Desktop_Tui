#!/usr/bin/env bash
# REBUILD_RUN_OK: gated privileged rebuild run, dry-run first.
# Never runs a real `nixos-rebuild switch`: only unit tests on the planner + source gate checks.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

pass() { echo "✓ $1"; }
fail() { echo "✗ $1"; exit 1; }

echo "=== Privileged rebuild run toehold (REBUILD_RUN_OK) ==="

echo "→ Unit tests: dry-run plan/toast + run uses panel copy string (DTUI_REBUILD_DRY_RUN=1)"
OUT=$(DTUI_REBUILD_DRY_RUN=1 nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo test --bin desktop-tui sys::tests::rebuild_ 2>&1')
echo "$OUT" | grep -E '^test sys::tests::rebuild_' || true
for t in rebuild_dry_run_env_values rebuild_dry_run_never_executes_rebuild_cmd rebuild_run_uses_panel_copy_string; do
  echo "$OUT" | grep -q "test sys::tests::$t ... ok" || { echo "$OUT" | tail -30; fail "unit test $t"; }
done
echo "$OUT" | grep -q "test result: ok. 3 passed" || fail "expected exactly 3 rebuild_ tests passing"
pass "dry-run path returns 'Dry-run privileged rebuild' toast, argv = pkexec true"

echo "→ Confirm gate still present"
grep -q "rebuild_priv_pending" src/client.rs || fail "rebuild_priv_pending missing"
grep -q "KeyCode::Char('y') | KeyCode::Char('Y') if self.rebuild_priv_pending => {" src/client.rs || fail "SystemInfo y gate missing"
N=$(grep -c "self.confirm_privileged_rebuild();" src/client.rs)
[ "$N" -eq 2 ] || fail "confirm_privileged_rebuild should be called from exactly the 2 y-confirm arms, got $N"
# Each call site must be directly under a KeyCode::Char('y') arm.
[ "$(grep -B1 "self.confirm_privileged_rebuild();" src/client.rs | grep -c "KeyCode::Char('y')")" -eq 2 ] || fail "run not gated by y"
# P only arms the prompt; it never runs.
grep -A 20 "KeyCode::Char('P') | KeyCode::Char('p') =>" src/client.rs | grep -q "self.rebuild_priv_pending = true;" || fail "P does not arm confirm"
grep -A 20 "KeyCode::Char('P') | KeyCode::Char('p') =>" src/client.rs | grep -q "confirm_privileged_rebuild" && fail "P runs without confirm"
pass "y confirm gate intact; P only arms the prompt"

echo "→ Run path uses get_rebuild_command (same as OSC52 copy)"
grep -q "let rebuild_cmd = crate::sys::get_rebuild_command();" src/client.rs || fail "get_rebuild_command not used"
grep -q 'c.arg("sh").arg("-c").arg(&rebuild_cmd);' src/client.rs || fail "pkexec sh -c rebuild_cmd missing"
grep -q "generate_osc52_copy_sequence(&rebuild_cmd)" src/client.rs || fail "OSC52 copy removed"
pass "run + copy share get_rebuild_command(); OSC52 copy kept"

echo "→ Docs"
grep -q 'DTUI_REBUILD_DRY_RUN=1' docs/STATUS.md && grep -q 'confirm `y` always required' docs/STATUS.md || fail "STATUS line missing"
pass "STATUS documents dry-run env + confirm"

echo "→ Ban list"
if grep -nE 'TODO|FIXME|stub' src/sys.rs src/client.rs; then fail "ban words"; fi
pass "ban-list clean"

echo "REBUILD_RUN_OK"
