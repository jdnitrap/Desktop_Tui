#!/usr/bin/env bash
# Live test: /api/grid?format=rgba and /ws/grid?format=rgba (WEB_RGBA_OK).
# daemon + web (token) → launch window → curl rgba frame → decode → len == cols*rows*4.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Web RGBA grid stream (WEB_RGBA_OK) ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web' 2>&1 | grep -E "^(error|\s+Finished)" | tail -3
BIN="$REPO_DIR/target/debug/desktop-tui"
[ -x "$BIN" ] || { echo "✗ binary missing"; exit 1; }

echo "→ Ban list (TODO|FIXME|stub in src/web.rs)"
if grep -nE 'TODO|FIXME|stub' src/web.rs; then echo "✗ ban words"; exit 1; fi
echo "✓ ban-list clean"

PORT=$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1]);s.close()')
TOKEN="rgba-secret-$$"
HOME_TMP=$(mktemp -d)
export HOME="$HOME_TMP" XDG_RUNTIME_DIR="$HOME_TMP/run" XDG_STATE_HOME="$HOME_TMP/state" XDG_CONFIG_HOME="$HOME_TMP/config"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_STATE_HOME" "$XDG_CONFIG_HOME"
DPID=""; WPID=""
cleanup() {
  "$BIN" kill >/dev/null 2>&1 || true
  [ -n "$WPID" ] && kill "$WPID" 2>/dev/null || true
  [ -n "$DPID" ] && kill "$DPID" 2>/dev/null || true
  rm -rf "$HOME_TMP"
}
trap cleanup EXIT

"$BIN" daemon >"$HOME_TMP/d.log" 2>&1 & DPID=$!
for _ in $(seq 1 30); do "$BIN" ps >/dev/null 2>&1 && break; sleep 0.1; done
"$BIN" web --port "$PORT" --token "$TOKEN" >"$HOME_TMP/w.log" 2>&1 & WPID=$!
for _ in $(seq 1 30); do curl -sf "http://127.0.0.1:$PORT/health" >/dev/null 2>&1 && break; sleep 0.1; done
"$BIN" launch sh -c 'printf "\033[41mREDBG\033[0m\n"; sleep 60' >/dev/null 2>&1
sleep 0.8
echo "✓ daemon=$DPID web=$WPID port=$PORT"

echo "→ Auth: no token → 401"
CODE=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/api/grid?format=rgba")
[ "$CODE" = "401" ] || { echo "✗ expected 401, got $CODE"; exit 1; }
echo "✓ 401 without token"

check_frame() {
  python3 -I -c '
import json, sys, base64
d = json.loads(sys.stdin.read())
assert d.get("format") == "rgba", d
assert d.get("window_id"), "empty window_id"
cols, rows = d["cols"], d["rows"]
raw = base64.b64decode(d["rgba_b64"])
assert len(raw) == cols * rows * 4, (len(raw), cols, rows)
assert all(raw[i] == 255 for i in range(3, len(raw), 4)), "alpha != 255"
px = {tuple(raw[i:i+3]) for i in range(0, len(raw), 4)}
assert len(px) >= 2, "expected red bg cells plus default bg, got %r" % px
print("cols=%d rows=%d bytes=%d distinct_rgb=%d" % (cols, rows, len(raw), len(px)))
'
}

echo "→ GET /api/grid?format=rgba&token=…"
BODY=$(curl -sf "http://127.0.0.1:$PORT/api/grid?format=rgba&token=$TOKEN")
grep -q '"format":"rgba"' <<<"$BODY" || { echo "✗ format field missing: ${BODY:0:200}"; exit 1; }
check_frame <<<"$BODY"
echo "✓ HTTP rgba frame (?token=)"

WID=$(python3 -I -c 'import json,sys;print(json.loads(sys.stdin.read())["window_id"])' <<<"$BODY")
echo "→ GET /api/grid?format=rgba&window_id=$WID (Bearer)"
curl -sf -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/api/grid?format=rgba&window_id=$WID" | check_frame
echo "✓ HTTP rgba frame by window_id (Bearer)"
CODE=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/api/grid?format=rgba&window_id=nope")
[ "$CODE" = "404" ] || { echo "✗ expected 404 for bad window_id, got $CODE"; exit 1; }
echo "✓ 404 for unknown window_id"

echo "→ WS /ws/grid?format=rgba"
FRAMES=$(nix-shell -p websocat --run "timeout 3 websocat -n 'ws://127.0.0.1:$PORT/ws/grid?format=rgba&token=$TOKEN'" 2>/dev/null | head -3 || true)
N=0
while IFS= read -r f; do
  [ -z "$f" ] && continue
  check_frame <<<"$f"
  N=$((N+1))
done <<<"$FRAMES"
[ "$N" -ge 1 ] || { echo "✗ no WS rgba frames"; exit 1; }
echo "✓ $N WS rgba frame(s)"

echo "→ compact still intact"
C=$(nix-shell -p websocat --run "timeout 2 websocat -n 'ws://127.0.0.1:$PORT/ws/grid?format=compact&token=$TOKEN'" 2>/dev/null | head -1 || true)
python3 -I -c 'import json,sys;d=json.loads(sys.stdin.read());assert {"w","c","r","t"}<=d.keys(),d' <<<"$C"
echo "✓ compact frame shape unchanged"

echo "WEB_RGBA_OK"
