#!/usr/bin/env bash
# Release 0.2.0 test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Release 0.2.0 (RELEASE_02_OK) ==="

# Verify CHANGELOG has [0.2.0] - 2026-12-19
echo "Verifying CHANGELOG has [0.2.0] - 2026-12-19..."
if grep -q "^## \[0.2.0\] - 2026-12-19" CHANGELOG.md; then
    echo "✓ [0.2.0] - 2026-12-19 found in CHANGELOG"
else
    echo "✗ [0.2.0] - 2026-12-19 not found in CHANGELOG"
    exit 1
fi

# Verify STATUS.md mentions 0.2.0 and has RELEASE_02_OK
echo "Verifying STATUS.md has RELEASE_02_OK..."
if grep -q "RELEASE_02_OK" docs/STATUS.md; then
    echo "✓ RELEASE_02_OK in STATUS.md labs list"
else
    echo "✗ RELEASE_02_OK not in STATUS.md labs list"
    exit 1
fi

# Verify STATUS.md mentions 0.2.0 docs cut
echo "Verifying STATUS.md mentions 0.2.0..."
if grep -q "0.2.0" docs/STATUS.md; then
    echo "✓ 0.2.0 mentioned in STATUS.md"
else
    echo "✗ 0.2.0 not mentioned in STATUS.md"
    exit 1
fi

# Verify README has version note
echo "Verifying README has 0.2.0 version note..."
if grep -q "0.2.0.*CHANGELOG" README.md; then
    echo "✓ 0.2.0 version note in README"
else
    echo "✗ 0.2.0 version note not in README"
    exit 1
fi

# Verify Cargo.toml version is 0.2.0
echo "Verifying Cargo.toml version is 0.2.0..."
if grep -q 'version = "0.2.0"' Cargo.toml; then
    echo "✓ Cargo.toml version is 0.2.0"
else
    echo "✗ Cargo.toml version not 0.2.0"
    exit 1
fi

# Verify Unreleased section is empty or minimal
echo "Verifying [Unreleased] section exists..."
if grep -q "^## \[Unreleased\]" CHANGELOG.md; then
    echo "✓ [Unreleased] section present"
else
    echo "✗ [Unreleased] section missing"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "RELEASE_02_OK"
