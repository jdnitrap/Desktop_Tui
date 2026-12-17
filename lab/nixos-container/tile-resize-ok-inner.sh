#!/bin/bash
set -e

# Test script for TILE_RESIZE_OK functionality
# This runs inside the nixos-container environment

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
rm -rf "${HOME}/.local/state/desktop-tui"

SOCK="${XDG_RUNTIME_DIR}/desktop-tui/socket"

# Clean up any existing daemon
if [[ -f /tmp/dtui-tile-resize.pid ]]; then
    kill "$(cat /tmp/dtui-tile-resize.pid)" 2>/dev/null || true
    rm -f /tmp/dtui-tile-resize.pid
fi

# Start daemon
echo "Starting daemon..."
"$BIN" daemon >/tmp/dtui-tile-resize.log 2>&1 &
echo $! >/tmp/dtui-tile-resize.pid
sleep 1

# Launch first window
echo "Launching first bash window..."
"$BIN" launch bash > /dev/null 2>&1 || true
sleep 0.3

# Launch second window
echo "Launching second bash window..."
"$BIN" launch bash > /dev/null 2>&1 || true
sleep 0.3

# Test with Python using socket directly
python3 - << 'PYEOF'
import json
import os
import socket
import sys

path = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000") + "/desktop-tui/socket"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(5)

try:
    s.connect(path)
except:
    print("Cannot connect to socket:", path, file=sys.stderr)
    sys.exit(1)

def line():
    buf = b""
    while b"\n" not in buf:
        chunk = s.recv(1024*1024)
        if not chunk:
            raise SystemExit("eof")
        buf += chunk
    return buf.split(b"\n", 1)[0]

try:
    # Read attached message
    assert b"Attached" in line()
    
    # 2. Sync and check initial split_ratio (should be 5)
    print("Checking initial split_ratio...")
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 5:
        print("✓ Initial split_ratio is 5")
    else:
        print("✗ Initial split_ratio is not 5")
        print("Response:", response)
        sys.exit(1)
    
    # 3. Send GrowSplit; Sync; assert ratio == 6
    print("Sending GrowSplit...")
    s.sendall(b'{"GrowSplit":null}\n')
    response = json.loads(line())  # StateUpdate after GrowSplit
    
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 6:
        print("✓ After GrowSplit, split_ratio is 6")
    else:
        print("✗ After GrowSplit, split_ratio is not 6")
        print("Response:", response)
        sys.exit(1)
    
    # 4. Send GrowSplit until 9; assert stays 9 on extra grow
    print("Growing split_ratio to 9...")
    for i in range(7, 10):
        s.sendall(b'{"GrowSplit":null}\n')
        response = json.loads(line())  # StateUpdate
    
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 9:
        print("✓ split_ratio is at max (9)")
    else:
        print("✗ split_ratio is not 9")
        print("Response:", response)
        sys.exit(1)
    
    # Try growing more (should stay at 9)
    s.sendall(b'{"GrowSplit":null}\n')
    response = json.loads(line())  # StateUpdate
    
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 9:
        print("✓ split_ratio stays at 9 on extra grow")
    else:
        print("✗ split_ratio changed from 9")
        print("Response:", response)
        sys.exit(1)
    
    # 5. Send ShrinkSplit to 1; assert floor
    print("Shrinking split_ratio to 1...")
    for i in range(8, 0, -1):
        s.sendall(b'{"ShrinkSplit":null}\n')
        response = json.loads(line())  # StateUpdate
    
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 1:
        print("✓ split_ratio is at min (1)")
    else:
        print("✗ split_ratio is not 1")
        print("Response:", response)
        sys.exit(1)
    
    # Try shrinking more (should stay at 1)
    s.sendall(b'{"ShrinkSplit":null}\n')
    response = json.loads(line())  # StateUpdate
    
    s.sendall(b'{"Sync":null}\n')
    response = json.loads(line())
    if response.get("StateUpdate", {}).get("split_ratio") == 1:
        print("✓ split_ratio stays at 1 on extra shrink")
    else:
        print("✗ split_ratio changed from 1")
        print("Response:", response)
        sys.exit(1)
    
    print("TILE_RESIZE_OK")
    s.close()
    
except Exception as e:
    print(f"Error: {e}", file=sys.stderr)
    import traceback
    traceback.print_exc()
    sys.exit(1)
PYEOF

# Cleanup
kill "$(cat /tmp/dtui-tile-resize.pid)" 2>/dev/null || true
rm -f /tmp/dtui-tile-resize.pid
