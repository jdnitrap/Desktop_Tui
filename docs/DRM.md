# DRM/KMS Spike — GUI in TTY

## Context

Desktop-tui runs in a TTY and uses ratatui for TUI rendering. Supporting native GUI apps requires a graphics backend. This spike probes for DRM (Direct Rendering Manager) and KMS (Kernel Mode Setting) availability to understand the landscape for future embedding a Wayland compositor (e.g., cage, wlroots-based).

## Probe Results

CLI: `desktop-tui drm-probe`

Checks:
- `/dev/dri/card*` present (KMS devices)
- `/dev/dri/renderD*` present (render nodes)
- DRM devices accessible (read-only open succeeds)
- `WAYLAND_DISPLAY` env var (existing nested backend)
- `DISPLAY` env var (X11 backend)

Output: JSON-like text lines + overall `drm_status: available|unavailable`

## Findings

- DRM probe runs without privilege (read-only device access only).
- Practical GUI support (MVP) uses `cage` + `grim` or similar headless Wayland + render-to-bitmap.
- Full compositor embed (KMS modeset, seat access) deferred post-MVP.

## Embed Roadmap

**Phased approach** (read-only → framebuffer → TTY):

1. **Render-node read-only probe** (toehold): `desktop-tui drm-embed-probe` lists `/dev/dri/renderD*`, opens read-only. Status: `embed_status=not_implemented`. ✓ Shipped.
2. **GBM/EGL probe toehold** (toehold): `cargo run --features gbm-probe -- drm-embed-probe` probes GBM/EGL availability without modeset. Reports `gbm_status` and `egl_status`. ✓ Shipped.
3. **GBM BO create toehold** (toehold): allocate 64×64 GBM buffer object, report geometry and handle, destroy. Reports `gbm_bo_status` and `gbm_bo: WxH stride=... handle=...`. ✓ Shipped.
4. **GBM/EGL framebuffer** (future): allocate GPU surface via GBM, render GUI app to it.
5. **Vulkan direct render** (future): Vulkan-based render target.
6. **TTY cell mapping** (future): convert framebuffer pixels to TTY cells + colors (sixel/kitty or dithered ANSI).

**Current status:** Steps 1–3 (probe toeholds + BO create) complete. No modeset, no KMS, no seat access.

## Next Steps (Future)

1. Conditional launch: if DRM available and config enabled, spawn a nested Wayland session.
2. GUI app detection + launcher integration.
3. Window/surface rendering into the TTY framebuffer (grim pipeline or similar).

## Why Not Now

- Complexity: requires Wayland server, seat management, render loop.
- TTY integration: mapping Wayland surfaces to ratatui/crossterm is non-trivial.
- MVP delivers value without it: focus on TUI, desktop paradigm, NixOS integration first.

---

**Current Status:** Spike only. Probe shipped, embed deferred.
