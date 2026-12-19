#!/usr/bin/env bash
# NixOS documentation test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== NixOS Docs (NIXOS_DOCS_OK) ==="

# Verify README has NixOS section
echo "Verifying README has NixOS section..."
if grep -q "^### On NixOS" README.md; then
    echo "✓ NixOS section found in README"
else
    echo "✗ NixOS section not found in README"
    exit 1
fi

# Verify rebuild command copy is documented
echo "Verifying README mentions copy rebuild command..."
if grep -q "copy rebuild command" README.md; then
    echo "✓ Copy rebuild command documented"
else
    echo "✗ Copy rebuild command not documented"
    exit 1
fi

# Verify README mentions rebuild is NOT privileged (handle markdown)
echo "Verifying README clarifies rebuild does not run privileged switch..."
if grep -E "does.*\*.*not.*run privileged|does not run privileged" README.md | grep -q "nixos-rebuild switch"; then
    echo "✓ Rebuild limitation documented"
else
    echo "✗ Rebuild limitation not documented"
    exit 1
fi

# Verify README mentions daemon+attach
echo "Verifying daemon/attach is documented..."
if grep -q "Daemon mode\|daemon.*attach\|desktop-tui attach" README.md; then
    echo "✓ Daemon/attach documented"
else
    echo "✗ Daemon/attach not documented"
    exit 1
fi

# Verify STATUS.md has updated NixOS row
echo "Verifying STATUS.md NixOS rebuild row..."
if grep -q "Generations panel.*copy rebuild command\|Does not run privileged" docs/STATUS.md; then
    echo "✓ STATUS.md NixOS row updated"
else
    echo "✗ STATUS.md NixOS row not updated"
    exit 1
fi

# Verify generations panel feature is mentioned
echo "Verifying generations panel is documented..."
if grep -q "Generations panel\|recent NixOS generations" README.md; then
    echo "✓ Generations panel documented"
else
    echo "✗ Generations panel not documented"
    exit 1
fi

# Verify ↑↓ keys are mentioned
echo "Verifying generation navigation keys documented..."
if grep -q "↑↓" README.md; then
    echo "✓ Generation navigation keys documented"
else
    echo "✗ Generation navigation keys not documented"
    exit 1
fi

# Verify OSC52 copy is mentioned
echo "Verifying OSC52 clipboard copy is documented..."
if grep -q "OSC52\|copy.*clipboard" README.md; then
    echo "✓ OSC52 clipboard copy documented"
else
    echo "✗ OSC52 clipboard copy not documented"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "NIXOS_DOCS_OK"
