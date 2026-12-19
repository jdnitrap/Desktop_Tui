#!/usr/bin/env bash
# Copy mode polish inner test: verify wiring and build.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
REPO=/repo

echo "=== Verifying source code implementations ==="
cd "$REPO"

# Verify new functions exist in copy_mode.rs
echo "Checking yank_line function..."
grep -q "pub fn yank_line" src/copy_mode.rs || {
  echo "ERROR: yank_line function not found"
  exit 1
}

echo "Checking count_matches function..."
grep -q "pub fn count_matches" src/copy_mode.rs || {
  echo "ERROR: count_matches function not found"
  exit 1
}

# Verify new unit tests exist
echo "Checking unit tests..."
grep -q "fn yank_entire_line" src/copy_mode.rs || {
  echo "ERROR: yank_entire_line test not found"
  exit 1
}

grep -q "fn count_matches_simple" src/copy_mode.rs || {
  echo "ERROR: count_matches_simple test not found"
  exit 1
}

grep -q "fn count_matches_case_insensitive" src/copy_mode.rs || {
  echo "ERROR: count_matches_case_insensitive test not found"
  exit 1
}

echo "=== Verifying wiring in source code ==="

# Check that Y key handler exists in client.rs
echo "Checking Y key handler..."
grep -q "KeyCode::Char('Y') =>" src/client.rs || {
  echo "ERROR: Y yank line key handler not found"
  exit 1
}

# Check that yank_line function is called
echo "Checking yank_line call in client.rs..."
grep -q "crate::copy_mode::yank_line" src/client.rs || {
  echo "ERROR: yank_line function call not found"
  exit 1
}

# Check that search query display shows match count in UI
echo "Checking count_matches in UI..."
grep -q "count_matches" src/ui/mod.rs || {
  echo "ERROR: count_matches call in UI not found"
  exit 1
}

# Check that search footer shows query with match count
echo "Checking search query display format..."
grep -q "SEARCH: /" src/ui/mod.rs || {
  echo "ERROR: search query display format not found in UI"
  exit 1
}

# Check hints include Y and search keys
echo "Checking Y hint..."
grep -q "Y yank line" src/ui/mod.rs || {
  echo "ERROR: Y yank line hint not found"
  exit 1
}

echo "Checking search hint..."
grep -q "/ search" src/ui/mod.rs || {
  echo "ERROR: search hint not found"
  exit 1
}

echo "=== Building to verify no errors ==="
if ! cargo build 2>&1 | tee /tmp/copy_polish_build.txt; then
  echo "ERROR: build failed"
  exit 1
fi

# Should have no errors (warnings OK)
if grep "^error" /tmp/copy_polish_build.txt || [ $? -eq 0 ]; then
  : # grep with -q would have set exit code, but we used tee so check explicitly
fi

if grep -q "^error" /tmp/copy_polish_build.txt; then
  echo "ERROR: build has errors"
  exit 1
fi

echo "COPY_POLISH_OK"
