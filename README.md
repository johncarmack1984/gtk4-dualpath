# gtk4-dualpath

Test harness and artifacts: [tauri-apps/winit-gtk4 #1](https://github.com/tauri-apps/winit-gtk4/pull/1) (gtk4 backend for winit) hosting a webview from [tauri-apps/wry #1767](https://github.com/tauri-apps/wry/pull/1767) (gtk4/webkit6 migration), attached through raw-window-handle.

## What's here

- `dualpath-harness/` - minimal winit-gtk4 app that attaches a wry webview with `build_as_child`. Dependencies pin both PR branches by rev.
- `dualpath-shots/` - screenshots, window-tree dumps, and app logs from the runs below.
- `panic-repro.log` - full backtrace of the winit-gtk4 `application` example resize panic (X11, Xvfb, no window manager).

## Test legs (2026-07-14)

| Leg | What runs | X11 (Xvfb) | Wayland (sway headless) |
|-----|-----------|------------|-------------------------|
| t1a | wry `gtk_simple` example (baseline) | renders | renders |
| t1b | stock winit host (wry `simple` example) | webview alive but blank at the default 200x200 bounds (no-WM artifact) | fails by design: `WaylandNotSupported` |
| t1c | winit-gtk4 host (this harness) | renders in-window; two GTK realize criticals at creation; `set_bounds` is a no-op on the XID-reparent path | renders; live resize and keyboard input work |

On the t1c Wayland leg, wry's `wayland` feature accepted the GDK surface handle from winit-gtk4 as-is. No changes to either PR branch; the harness is the only new code.

Scope: headless wlroots (sway) only. Says nothing about KDE or GNOME native-Wayland behavior, which fail differently.

## Running

Debian trixie container with `libgtk-4-dev`, `libwebkitgtk-6.0-dev`, Rust stable. X11 via Xvfb, Wayland via sway headless.

Two env notes for CI or unprivileged containers: `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` (WebKit's bwrap sandbox aborts otherwise) and `WEBKIT_DISABLE_DMABUF_RENDERER=1` under Xvfb.

`cargo run` in `dualpath-harness/`. `DUALPATH_PUMP=1` additionally calls `wry::pump_platform_events()` from `about_to_wait`, to test whether the non-GTK-host helper double-pumps when the host loop is already GTK. Default is off: the gtk4 host loop already pumps.

## Panic repro

`panic-repro.log`: winit-gtk4's own `application` example, X11 under Xvfb with no window manager, window grown in 30 px steps. Panics with `index out of bounds: the len is 592900 but the index is 592900`, where 592900 is 770x770, the last size delivered to the app, while the surface had already stepped to 800. Reproducing without a compositor rules out KDE- or Wayland-specific causes.
