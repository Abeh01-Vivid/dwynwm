# DwynWM

A lightweight, modern Wayland tiling compositor written in Rust, inspired by
Hyprland but designed for low resource consumption and older hardware.

> Status: **Phase 2 — nested Wayland compositor**. DwynWM runs inside an
> existing Wayland session, accepts Wayland clients, composites xdg-shell
> toplevels with damage tracking, and supports keyboard and pointer focus.
> Windows overlap; the tiling layout engine arrives in Phase 3.

## Requirements

- Rust 1.88 or newer (developed with 1.99 on Void Linux)
- A Wayland session (for the nested backend)
- System libraries: `wayland`, `wayland-protocols`, `xkbcommon`, `EGL`,
  `GLESv2`, `gbm`, `libdrm`, `libudev`, `pixman`, `fontconfig`

Void Linux packages for the current phase:

```sh
xbps-install base-devel pkg-config wayland-devel wayland-protocols \
  libxkbcommon-devel MesaLib-devel libdrm-devel eudev-libudev-devel \
  pixman-devel fontconfig-devel
```

The native DRM/KMS backend (Phase 5) will additionally require
`libinput-devel` and `libseat-devel`. XWayland support (Phase 6) will require
the `xorg-server-xwayland` package.

## Build and run

```sh
cargo build
cargo run -- --version
cargo run -- --backend nested --command /usr/bin/alacritty
```

The compositor prints the Wayland socket name it created. Clients launched by
DwynWM inherit `WAYLAND_DISPLAY`; external clients can connect explicitly:

```sh
WAYLAND_DISPLAY=wayland-1 alacritty
```

`RUST_LOG` overrides the default `--log-level info`. Stop the compositor with
`Ctrl+C` or `SIGTERM`, or by closing the nested window.

The nested backend requests an OpenGL ES 3 context and automatically falls back
to OpenGL ES 2 when the driver does not expose ES 3 configs (for example Gen5
Intel graphics). If neither version can find a hardware EGL window config (for
example in a software-rendered session), DwynWM restarts itself once with
`LIBGL_ALWAYS_SOFTWARE=1`. The variable is not passed on to clients, so only the
compositor uses software rendering. Set `LIBGL_ALWAYS_SOFTWARE=1` yourself to
skip the extra startup attempt, or set `DWYNMWM_SOFTWARE_FALLBACK=1` to prevent
the automatic restart.

The nested backend currently requests a redraw continuously because it has no
damage-driven frame trigger yet. Damage tracking is already used for rendering;
scheduling frames only when damage occurs is part of the optimization phase.

## Architecture

The package is split into a library and a thin binary:

- `src/lib.rs` exposes modules that must remain testable without a compositor.
- `src/main.rs` owns process startup, logging, and the Calloop event loop.
- `src/state.rs` holds the centralized compositor state passed to Calloop.
- `src/cli.rs` defines the command-line interface.
- `src/backend/` contains backend initialization; `winit.rs` is the nested
  development backend.
- `src/wayland/` contains protocol handlers for compositor, seat, output, and
  xdg-shell.
- `src/input.rs` translates backend input events into seat events.

The layout engine (Phase 3) will operate on plain Rust data structures and
return geometry; it will not depend on Smithay surfaces. Configuration
(Phase 4) is loaded once and converted into Rust structures rather than calling
Lua during rendering or layout.

Smithay is compiled with `default-features = false`; backend features are
opt-in so the nested development backend does not require native input or
session libraries.
