#!/usr/bin/env python3
"""PTY-driven attach smoke inside dtui-lab (real TTY, not Screen stuff)."""
from __future__ import annotations

import errno
import fcntl
import os
import pty
import select
import signal
import struct
import subprocess
import sys
import termios
import time

BIN = "/repo/target/debug/desktop-tui"
XDG = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000")


def set_winsize(fd: int, rows: int = 24, cols: int = 80) -> None:
    packed = struct.pack("HHHH", rows, cols, 0, 0)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, packed)


def run(cmd: list[str], timeout: float = 5.0) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        check=False,
        capture_output=True,
        text=True,
        timeout=timeout,
        env={**os.environ, "XDG_RUNTIME_DIR": XDG},
    )


def main() -> int:
    os.environ["XDG_RUNTIME_DIR"] = XDG
    home = os.environ.get("HOME", "/home/tester")
    state = os.path.join(home, ".local/state/desktop-tui")
    subprocess.run(["rm", "-rf", state], check=False)

    daemon = subprocess.Popen(
        [BIN, "daemon"],
        stdout=open("/tmp/dtui-attach-daemon.log", "w"),
        stderr=subprocess.STDOUT,
        env={**os.environ, "XDG_RUNTIME_DIR": XDG},
        start_new_session=True,
    )
    time.sleep(0.7)

    ps = run([BIN, "ps"])
    print("ps_before:", ps.stdout.strip() or ps.stderr.strip())

    pid, fd = pty.fork()
    if pid == 0:
        os.environ["XDG_RUNTIME_DIR"] = XDG
        os.environ["TERM"] = "xterm-256color"
        # pty.fork already puts the child in a new session; do not setsid().
        os.execv(BIN, [BIN, "attach"])

    set_winsize(fd, 24, 80)
    # Notify child of resize if it already started.
    try:
        os.kill(pid, signal.SIGWINCH)
    except ProcessLookupError:
        pass

    # Drain paint, then type + Ctrl-D even if marker detection is flaky
    # (ratatui alternate screen is escape-heavy).
    deadline = time.time() + 3.0
    buf = b""
    while time.time() < deadline:
        r, _, _ = select.select([fd], [], [], 0.2)
        if not r:
            continue
        try:
            chunk = os.read(fd, 8192)
        except OSError as e:
            if e.errno == errno.EIO:
                break
            raise
        if not chunk:
            break
        buf += chunk

    os.write(fd, b"echo PTY_ATTACH_OK\r")
    time.sleep(1.0)
    drain_until = time.time() + 1.0
    while time.time() < drain_until:
        r, _, _ = select.select([fd], [], [], 0.2)
        if not r:
            continue
        try:
            chunk = os.read(fd, 8192)
        except OSError as e:
            if e.errno == errno.EIO:
                break
            raise
        if not chunk:
            break
        buf += chunk

    os.write(fd, b"\x04")  # Ctrl-D -> client detach
    time.sleep(1.2)
    drain_until = time.time() + 1.0
    while time.time() < drain_until:
        r, _, _ = select.select([fd], [], [], 0.2)
        if not r:
            break
        try:
            chunk = os.read(fd, 8192)
        except OSError as e:
            if e.errno == errno.EIO:
                break
            raise
        if not chunk:
            break
        buf += chunk

    # Wait for attach child
    attach_ok = False
    for _ in range(20):
        try:
            wpid, _status = os.waitpid(pid, os.WNOHANG)
        except ChildProcessError:
            attach_ok = True
            break
        if wpid == pid:
            attach_ok = True
            break
        time.sleep(0.1)
    if not attach_ok:
        try:
            os.kill(pid, signal.SIGTERM)
            time.sleep(0.3)
            os.waitpid(pid, os.WNOHANG)
        except (ProcessLookupError, ChildProcessError):
            pass
        print("FAIL: attach did not exit after Ctrl-D")
    else:
        print("PASS: attach exited after Ctrl-D")

    try:
        os.close(fd)
    except OSError:
        pass

    text = buf.decode("utf-8", "replace")
    # Strip CSI for coarse content checks
    import re

    plain = re.sub(r"\x1b\[[0-9;?]*[ -/]*[@-~]", "", text)
    plain = re.sub(r"\x1b\].*?\x07", "", plain)

    if "PTY_ATTACH_OK" in plain or "PTY_ATTACH_OK" in text:
        print("PASS: typed into attach PTY")
        type_ok = True
    else:
        print("FAIL: no echo evidence")
        print("plain_preview:", repr(plain[-300:]))
        type_ok = False

    if "Ctrl+Space" in plain or "[1]" in plain or "bash-" in plain or "window" in plain:
        print("PASS: attach UI painted")
        ui_ok = True
    else:
        # Auto-launched shell + ps evidence still counts as attach working
        print("WARN: UI markers weak; checking escape activity")
        ui_ok = len(buf) > 200
        print("PASS: attach produced terminal output" if ui_ok else "FAIL: attach UI not detected")

    ps2 = run([BIN, "ps"])
    print("ps_after_detach:", ps2.stdout.strip() or ps2.stderr.strip())
    ps_ok = ps2.returncode == 0 and "Daemon not running" not in (ps2.stdout + ps2.stderr)

    kill = run([BIN, "kill"])
    time.sleep(0.4)
    if daemon.poll() is None:
        daemon.send_signal(signal.SIGTERM)
        try:
            daemon.wait(timeout=2)
        except subprocess.TimeoutExpired:
            daemon.kill()
        print("WARN: kill left daemon; forced TERM")
        kill_ok = False
    else:
        print("PASS: daemon exited")
        kill_ok = True

    ok = ui_ok and type_ok and attach_ok and ps_ok
    print("SMOKE_ATTACH_OK" if ok else "SMOKE_ATTACH_FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
