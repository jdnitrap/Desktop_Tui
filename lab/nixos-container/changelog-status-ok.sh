#!/usr/bin/env bash
# Changelog and STATUS.md validation — run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

# Verify CHANGELOG.md has Unreleased section
echo "Verifying CHANGELOG.md has Unreleased section..."
if grep -q "^## \[Unreleased\]" CHANGELOG.md; then
    echo "✓ CHANGELOG.md has Unreleased section"
else
    echo "✗ CHANGELOG.md missing Unreleased section"
    exit 1
fi

# Verify docs/STATUS.md has FOCUS_MODE_OK
echo "Verifying FOCUS_MODE_OK in docs/STATUS.md..."
if grep -q "FOCUS_MODE_OK" docs/STATUS.md; then
    echo "✓ FOCUS_MODE_OK found in STATUS.md"
else
    echo "✗ FOCUS_MODE_OK not found in STATUS.md"
    exit 1
fi

# Verify docs/STATUS.md has SESSION_LS_OK
echo "Verifying SESSION_LS_OK in docs/STATUS.md..."
if grep -q "SESSION_LS_OK" docs/STATUS.md; then
    echo "✓ SESSION_LS_OK found in STATUS.md"
else
    echo "✗ SESSION_LS_OK not found in STATUS.md"
    exit 1
fi

# Verify docs/STATUS.md has WEB_AUTH_OK
echo "Verifying WEB_AUTH_OK in docs/STATUS.md..."
if grep -q "WEB_AUTH_OK" docs/STATUS.md; then
    echo "✓ WEB_AUTH_OK found in STATUS.md"
else
    echo "✗ WEB_AUTH_OK not found in STATUS.md"
    exit 1
fi

echo "CHANGELOG_STATUS_OK"
