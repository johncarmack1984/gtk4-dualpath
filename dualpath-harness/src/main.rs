//! T1c: winit-gtk4 (gtk4 backend, PR #1) as host window, wry gtk4-webkit6 branch
//! (PR #1767) as webview via rwh_06 build_as_child. X11 leg under Xvfb.

use raw_window_handle::{HandleError, HasWindowHandle, WindowHandle};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{Rect, WebViewBuilder};

const PAGE: &str = r#"<html>
<head><title>dualpath-start</title></head>
<body style="background:#226622;color:#ffffff;font-family:monospace">
<h1 id="h" style="font-size:48px">DUALPATH OK</h1>
<input id="i" style="font-size:36px;width:90%" autofocus
 oninput="document.getElementById('h').textContent=this.value">
<script>window.onload = () => document.getElementById('i').focus();</script>
</body></html>"#;

/// `build_as_child<W: HasWindowHandle>` needs a Sized W; winit 0.31 windows are
/// `Box<dyn Window>`. Thin sized wrapper delegating to the dyn Window impl.
struct WinRef<'a>(&'a dyn Window);

impl HasWindowHandle for WinRef<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

#[derive(Default)]
struct App {
    window: Option<Box<dyn Window>>,
    webview: Option<wry::WebView>,
}

impl ApplicationHandler for App {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let window = event_loop
            .create_window(WindowAttributes::default().with_title("dualpath-host"))
            .expect("create_window failed");
        match WinRef(&*window).window_handle() {
            Ok(h) => eprintln!("HARNESS: window created; raw handle = {:?}", h.as_raw()),
            Err(e) => eprintln!("HARNESS: window created; handle ERROR = {e:?}"),
        }
        let webview = WebViewBuilder::new()
            .with_html(PAGE)
            .with_bounds(Rect {
                position: LogicalPosition::new(0, 0).into(),
                size: LogicalSize::new(1000, 700).into(),
            })
            .build_as_child(&WinRef(&*window))
            .expect("build_as_child failed");
        eprintln!("HARNESS: webview built and attached");
        self.window = Some(window);
        self.webview = Some(webview);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::SurfaceResized(size) => {
                if let (Some(window), Some(webview)) = (&self.window, &self.webview) {
                    let logical = size.to_logical::<u32>(window.scale_factor());
                    eprintln!("HARNESS: resized to {logical:?}");
                    let _ = webview.set_bounds(Rect {
                        position: LogicalPosition::new(0, 0).into(),
                        size: LogicalSize::new(logical.width, logical.height).into(),
                    });
                }
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &dyn ActiveEventLoop) {
        // Host loop IS gtk4; default = no manual pumping. DUALPATH_PUMP=1 to test
        // whether wry's non-GTK-host helper double-pumps or is harmless/needed.
        if std::env::var_os("DUALPATH_PUMP").is_some() {
            wry::pump_platform_events();
        }
    }
}

fn main() {
    eprintln!(
        "HARNESS: starting; DISPLAY={:?} WAYLAND_DISPLAY={:?} PUMP={}",
        std::env::var("DISPLAY").ok(),
        std::env::var("WAYLAND_DISPLAY").ok(),
        std::env::var_os("DUALPATH_PUMP").is_some(),
    );
    let event_loop = EventLoop::new().expect("EventLoop::new failed");
    event_loop.run_app(App::default()).expect("run_app failed");
}
