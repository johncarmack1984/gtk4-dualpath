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

## Ordering probe and tested fix (2026-07-15)

Follow-up to the panic repro, isolating the bug from the example's softbuffer drawing.

- `dualpath-harness/src/bin/probe.rs` - links no softbuffer and draws nothing. Logs every delivered `SurfaceResized` and compares a live `surface_size()` at each `RedrawRequested`. Against the pinned rev, one ramp pass produced 162 redraws where the live size was ahead of anything the app had been delivered, out of 208 size deliveries; the first redraw arrives before any size event at all (`dualpath-shots/ramp-probe-unpatched.log`). Softbuffer is the messenger, not the cause: noop-ing the example's draw hides the panic but not the stale deliveries.
- `run-ramp.sh` - drives the grow/shrink ramp plus a rapid-jitter phase with xdotool. The jitter phase triggers the panic reliably: unpatched `application` dies in the first cycle with `len is 490000 but the index is 490000`, the 700 to 708 step (`dualpath-shots/ramp-app-unpatched.log`).
- `coherence-fix.diff` - dispatch-time fix in the backend event loop (+56/-2, applies to the pinned rev): track the last delivered size per window, coalesce duplicate `SurfaceResized`, synthesize the missing one before `RedrawRequested` when the live size differs. Restores the invariant that a redraw never observes a size the app wasn't told about.

With the diff applied: the stock `application` example survives three full ramp cycles, 205 size events, no panic (`ramp-app-patched.log`); the probe reports zero incoherent redraws over 1000+ redraws and 253 deliveries (`ramp-probe-patched.log`); and the t1c harness legs are unchanged on both display servers (`t1c-fixcheck-app.log`, `t1c-wl-fixcheck-app.log`, `t1c-wl-fixcheck-typed.png`).

## v2: delivered-size snapshot, rebased to the current PR head (2026-07-15, later)

`coherence-fix-v2.diff` supersedes `coherence-fix.diff`. It targets the PR head as of this writing (`fd00cd9`, cursor-grab commit included) and hardens the same fix: in addition to dispatch-time coalescing and synthesis, `surface_size()` now returns the last size actually delivered to the application (falling back to the live size before the first delivery), with the live GTK-side value kept as an internal `current_surface_size()`. With v1, an application that queries `surface_size()` mid-callback could in principle still observe a size newer than its last `SurfaceResized` if something iterates the GLib main context inside an event callback - which webview hosts do. v2 makes that impossible by construction, and moving the tracking onto the window drops v1's per-loop `HashMap` and its `Destroyed` cleanup. Net +71/-2 across the same two files; examples stay stock.

Validation at `fd00cd9` + v2 (same Xvfb ramp driver): stock `application` survives the full ramp 4 of 4 runs, ~205 size events each (`ramp-app-v2-r1..r4.log`); the probe reports zero incoherent redraws, 252 deliveries (`ramp-probe-v2.log`); the webview-hosting legs are unchanged on X11 and Wayland, including typed input end-to-end (`t1c-v2-app.log`, `t1c-wl-v2-app.log`, `t1c-wl-v2-typed.png`); rustfmt and clippy clean for the crate. As a control, v1 applied to the same head also survives 4 of 4 (`ramp-app-v1-fd00cd9-r1..r4.log`), so v2 is a hardening and a rebase, not a correction.

Side observation, separate from the GTK4 backend: the same ramp driver panics the stock **winit-x11** backend with the identical `len is N but the index is N` signature when the example is built with default features and the picker selects X11 (winit `0.31.0-beta.2` as vendored at `74777f7`). Seven deaths out of nine runs, always in the jitter phase; two logs with full backtraces in `x11-jitter-panic-r1.log` / `x11-jitter-panic-r2.log`. Not filed anywhere yet.

## Upstream fix verified at `268efbf`, and one new observation (2026-07-16)

The maintainer reworked event delivery on the PR branch (`268efbf`, "refactor(gtk4): coalesce CloseRequested and RedrawRequested events"): those two events no longer travel through the event sink at all. They are tracked as per-window request flags and dispatched at the end of each loop cycle, after all queued window events drain. Every pending `SurfaceResized` is therefore delivered before any `RedrawRequested`, and the original crash ordering is gone by construction.

Verified here with the same drivers, stock example, gtk4-only build: the resize ramp survives 4 of 4 runs, 207-208 size events each (`ramp-app-amr268-r1..r4-app.log`), and the probe reports zero incoherent redraws across the full run (`ramp-probe-amr268-app.log`). The `05faf43` commit above it is formatting-only.

The probe run also surfaced a regression: redraw delivery is no longer paced by the frame clock. Before the rework, `RedrawRequested` was pushed from the frame-clock update callback; now the end-of-cycle dispatch fires whenever the request flag is set, without waiting for the clock. A new window-state field (`FrameClockState`, set to `Received` by the frame-clock callback) looks like the intended gate but is never read. The probe re-requests a redraw in `about_to_wait`, the pattern winit's own examples use for continuous rendering. Under the previous dispatch that produced about 1,000 redraws over the ramp; at `268efbf` the same probe source logs 6,715,400 (roughly 100k per second, CPU-bound). The heartbeat lines in `ramp-probe-amr268-app.log` show the counter.

Still open from the v2 notes: exact-duplicate `SurfaceResized` deliveries are not coalesced, and `surface_size()` still returns the live GTK size rather than the last delivered one, so the mid-callback observation window for webview hosts remains. `coherence-fix-v2.diff` does not apply to the reworked dispatch; the ideas stand, the patch is historical.

## Re-verified on `master` after the merge (2026-07-17)

PR #1 merged 2026-07-16; `master` sits one commit past the merge (`be71004`, cursor positioning on Wayland, no event-loop changes). Probe re-run at `be71004` with the same driver and gtk4-only build: survives the full ramp, zero incoherent redraws across 6,260,000, 206 size deliveries (`ramp-probe-be71004-app.log`). The pacing observation above is unchanged on `master`: the end-of-cycle dispatch still fires whenever the request flag is set, and `FrameClockState::Received` is still write-only.

## Pacing fixed upstream at `e501ece` (2026-07-20)

The observation above was filed as [winit-gtk4 #2](https://github.com/tauri-apps/winit-gtk4/issues/2) and fixed the same week (`e501ece`, "fix(gtk4): pace redraws with frame clock", closed the issue). The gate is now read: `UnownedWindow::take_redraw_requested()` wraps the raw flag take, requires `FrameClockState::Received` before dispatching, and clears it back to `None` on delivery, so each redraw costs one clock tick. `WindowRequests::take_redraw_requested` drops to private, and a window with no frame clock falls back to the unpaced take, which keeps an unrealized window from stalling.

Both heads were re-measured here on the same machine, same driver, same gtk4-only build, X11 under Xvfb with no WM: the probe logs 5,670,800 redraws at `be71004` (`ramp-probe-be71004-2026-07-20-app.log`) and stops just past 1,000 at `e501ece` across three runs (`ramp-probe-e501ece-r1..r3-app.log`), which is the rate the pre-rework frame-clock path produced. Zero incoherent redraws at both heads, 206 to 213 size deliveries per run, so the coalescing fix from `268efbf` is intact. The stock `application` example survives the ramp 3 of 3 runs at the fix (`ramp-app-e501ece-r1..r3-app.log`).

Still open from the v2 notes, and unchanged by this fix: exact-duplicate `SurfaceResized` deliveries are not coalesced, and `surface_size()` returns the live GTK size rather than the last delivered one.
