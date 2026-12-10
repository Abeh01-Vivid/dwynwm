# DwynWM

A lightweight, modern Wayland tiling compositor written in Rust, inspired by
Hyprland but designed for low resource consumption and older hardware.

> Status: **Phase 1 — project foundation**. The application has a CLI,
> centralized state, logging, and a Calloop event loop. It does not composite
> Wayland clients yet. The nested Smithay backend arrives in Phase 2.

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
cargo run -- --backend nested
```

`RUST_LOG` overrides the default `--log-level info`. Stop the event loop with
`Ctrl+C` or `SIGTERM`.

## Architecture

The package is split into a library and a thin binary:

- `src/lib.rs` exposes modules that must remain testable without a compositor.
- `src/main.rs` owns process startup, logging, and the Calloop event loop.
- `src/state.rs` holds the centralized compositor state passed to Calloop.
- `src/cli.rs` defines the command-line interface.

The layout engine (Phase 3) will operate on plain Rust data structures and
return geometry; it will not depend on Smithay surfaces. Configuration
(Phase 4) is loaded once and converted into Rust structures rather than calling
Lua during rendering or layout.

Smithay is compiled with `default-features = false`; backend features are
opt-in so the nested development backend does not require native input or
session libraries.
