#!/usr/bin/env bash
# DRM embed probe test
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== DRM Embed Probe (DRM_EMBED_OK) ==="

# Build the project
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Test drm-embed-probe command
echo "Testing drm-embed-probe command..."
OUTPUT=$(nix develop -c cargo run --quiet -- drm-embed-probe 2>&1)

if echo "$OUTPUT" | grep -q "drm_render_nodes:"; then
    echo "✓ drm-embed-probe lists render nodes"
else
    echo "✗ drm-embed-probe missing render nodes output"
    exit 1
fi

if echo "$OUTPUT" | grep -q "embed_status:"; then
    echo "✓ drm-embed-probe reports embed_status"
else
    echo "✗ drm-embed-probe missing embed_status"
    exit 1
fi

# Verify embed_status is not_implemented when render node opens
if echo "$OUTPUT" | grep -q "embed_status: not_implemented" || \
   echo "$OUTPUT" | grep -q "embed_status: unavailable"; then
    echo "✓ embed_status set correctly"
else
    echo "✗ embed_status not set"
    exit 1
fi

# Verify docs updated
if grep -iq "embed roadmap" docs/DRM.md; then
    echo "✓ Embed roadmap documented"
else
    echo "✗ Embed roadmap not documented"
    exit 1
fi

if grep -iq "embed_status" docs/DRM.md; then
    echo "✓ embed_status documented"
else
    echo "✗ embed_status not documented"
    exit 1
fi

# Verify drm-probe still works
echo "Verifying drm-probe still works..."
if nix develop -c cargo run --quiet -- drm-probe 2>&1 | grep -q "drm_status:"; then
    echo "✓ drm-probe command still works"
else
    echo "✗ drm-probe command broken"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "DRM_EMBED_OK"
