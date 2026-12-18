#!/usr/bin/env bash
set -euo pipefail

install -d -o tester -g users /run/user/1000
chmod +x /repo/lab/nixos-container/nest2-ok-inner.sh

sudo -u tester env XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/tester \
  bash /repo/lab/nixos-container/nest2-ok-inner.sh

echo "✓ Container tests passed"
echo "NEST2_OK from container wrapper"
