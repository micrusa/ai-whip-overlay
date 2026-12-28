# ai-whip-overlay

Ultra-lightweight X11 transparent desktop overlay written in **pure Rust** (zero external crates) that pops up in the corner of your screen whenever **Antigravity** or **Codex** is actively working — keeping them motivated.

<p align="center">
  <img src="assets/demo.gif" alt="ai-whip-overlay demo" />
</p>

## Features

- **Zero external Rust crates** — links directly against `libX11`, `libXext` (`XShape`), `libcairo`, and `libsqlite3`.
- **~0.0% CPU & ~2.2 MB RAM while animating** — pre-renders the full animation loop once into X11 server-side `Pixmap`s (`color_pixmap` + 1-bit `mask_pixmap`) and swaps frames via `XCopyArea` + `XShapeCombineMask`.
- **Zero-lag monitor detection** — uses `xrandr --current` (cached geometry, no hardware EDID/I2C probes).
- **Click-through transparent regions** with interactive click actions on visible pixels:
  - **Double-click (`2×`)**: snooze/hide for 30 minutes (configurable via `--snooze-minutes`).
  - **Triple-click (`3×`)**: cleanly stop the service until next reboot (or manual `systemctl --user start`).
- **Smart activity detection** — watches `mtime`/size of local state before touching SQLite and caches process lookups.

## Requirements (Ubuntu / Debian)

```bash
sudo apt install libx11-dev libxext-dev libcairo2-dev libsqlite3-dev x11-xserver-utils
```

## Build & Install

```bash
cargo build --release
install -m 755 target/release/ai-whip-overlay ~/.local/bin/ai-whip-overlay
```

### Run as a `systemd --user` service

```bash
mkdir -p ~/.config/systemd/user
cp systemd/ai-whip-overlay.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now ai-whip-overlay.service
```

## CLI Options

```text
ai-whip-overlay [OPTIONS]

  --demo [antigravity|codex|both|cycle]   Preview animation without waiting for live activity
  --seconds N                             Auto-exit after N seconds (demo mode)
  --scale F                               Scale factor (default: 1.0)
  --fps N                                 Animation framerate, 8–30 (default: 15)
  --margin-x N --margin-y N               Corner offset in pixels (default: 20)
  --monitor NAME                          Target a specific xrandr output
  --snooze-minutes N                      Double-click snooze duration (default: 30)
  --replace                               Replace any existing running instance
  --stop                                  Stop the running instance
  --preview-png PATH                      Render a single preview PNG frame
  --export-frames DIR                     Export a full seamless loop of PNG frames
```
