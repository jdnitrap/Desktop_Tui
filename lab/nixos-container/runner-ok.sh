#!/usr/bin/env bash
# Runner action test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

# Build the project
echo "Building desktop-tui..."
if nix develop -c cargo build --bin desktop-tui 2>&1 | grep -q "Finished"; then
    echo "✓ Build succeeded"
else
    echo "✗ Build failed"
    nix develop -c cargo build --bin desktop-tui
    exit 1
fi

# Run calculator unit tests
echo "Running calculator unit tests..."
if nix develop -c cargo test runner:: 2>&1 | grep -q "test result: ok"; then
    echo "✓ Calculator tests passed"
else
    echo "✗ Calculator tests failed"
    nix develop -c cargo test runner::
    exit 1
fi

# Verify prefix ';' opens runner
echo "Verifying prefix ';' key handler..."
if grep -q "KeyCode::Char(';')" src/client.rs && grep -q "AppMode::Runner" src/client.rs; then
    echo "✓ Prefix ';' opens runner"
else
    echo "✗ Prefix ';' key handler not found"
    exit 1
fi

# Verify no unreachable 'r' pattern for runner
echo "Verifying 'r' is for reload (not runner)..."
if grep -A 1 "KeyCode::Char('r')" src/client.rs | grep -q "reload_config"; then
    echo "✓ Prefix 'r' is for reload"
else
    echo "✗ Prefix 'r' not for reload"
    exit 1
fi

# Verify Runner mode exists
echo "Verifying Runner mode..."
if grep -q "AppMode::Runner" src/ui/mod.rs; then
    echo "✓ Runner mode exists"
else
    echo "✗ Runner mode not found"
    exit 1
fi

# Verify runner drawing function
echo "Verifying draw_runner function..."
if grep -q "pub fn draw_runner" src/ui/mod.rs; then
    echo "✓ draw_runner function exists"
else
    echo "✗ draw_runner function not found"
    exit 1
fi

# Verify generations action
echo "Verifying generations action..."
if grep -q '"generations"' src/client.rs && grep -q "list_nixos_generations" src/client.rs; then
    echo "✓ Generations action found"
else
    echo "✗ Generations action not found"
    exit 1
fi

# Verify rebuild action
echo "Verifying rebuild action..."
if grep -q '"rebuild"' src/client.rs && grep -q "get_rebuild_command" src/client.rs; then
    echo "✓ Rebuild action found"
else
    echo "✗ Rebuild action not found"
    exit 1
fi

# Verify calc action
echo "Verifying calc action..."
if grep -q '"calc"' src/client.rs && grep -q "runner::evaluate_expr" src/client.rs; then
    echo "✓ Calc action found"
else
    echo "✗ Calc action not found"
    exit 1
fi

# Verify runner in hints
echo "Verifying runner in hints..."
if grep -q "; = runner" src/ui/mod.rs && grep -q "r = reload" src/ui/mod.rs; then
    echo "✓ Runner and reload in Prefix hints"
else
    echo "✗ Runner or reload not properly in hints"
    exit 1
fi

echo "RUNNER_OK"
