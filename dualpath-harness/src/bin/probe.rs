//! Event-ordering probe: winit-gtk4 only, ZERO softbuffer, no drawing at all.
//! Logs every delivered SurfaceResized and compares the live surface_size()
//! at each RedrawRequested against the last delivered size. Any INCOHERENT
//! line means the app was asked to draw while holding a stale size — the
//! condition that indexes off the end of a correctly-sized buffer.

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Default)]
struct Probe {
    window: Option<Box<dyn Window>>,
    delivered: Option<PhysicalSize<u32>>,
    redraws: u64,
    incoherent: u64,
}

impl ApplicationHandler for Probe {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let window = event_loop
            .create_window(WindowAttributes::default().with_title("ordering-probe"))
            .expect("create_window failed");
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::SurfaceResized(size) => {
                self.delivered = Some(size);
                println!("PROBE delivered SurfaceResized {}x{}", size.width, size.height);
            }
            WindowEvent::RedrawRequested => {
                self.redraws += 1;
                if let Some(window) = &self.window {
                    let live = window.surface_size();
                    if self.delivered != Some(live) {
                        self.incoherent += 1;
                        println!(
                            "PROBE INCOHERENT at redraw #{}: delivered={:?} live={}x{} (total {})",
                            self.redraws, self.delivered, live.width, live.height, self.incoherent
                        );
                    } else if self.redraws % 200 == 0 {
                        println!(
                            "PROBE heartbeat: redraw #{} coherent at {}x{} (incoherent so far: {})",
                            self.redraws, live.width, live.height, self.incoherent
                        );
                    }
                }
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &dyn ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
    println!("PROBE starting: no softbuffer linked, nothing is drawn");
    let event_loop = EventLoop::new().expect("EventLoop::new failed");
    event_loop.run_app(Probe::default()).expect("run_app failed");
}
