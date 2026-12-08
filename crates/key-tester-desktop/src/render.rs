//! The render thread: runs the app and egui, and paints with wgpu.
//!
//! The event-loop thread only stamps and translates input ([`Input`]) and queues it
//! here. Keeping frame work (and the wait for vsync inside `present`) off that thread
//! means input timestamps are taken when the OS delivers each event, not when a frame
//! gets around to it — which is what the polling-rate and reaction tests measure.
//! Frames, in turn, are paced by the display, which the refresh-rate test measures.

use std::num::NonZeroU32;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::{Key, KeyboardShortcut, Modifiers, ViewportId};
use egui_wgpu::winit::Painter;
use key_tester_core::ResolvedTheme;
use key_tester_ui::{KeyTesterApp, Routing, TimedInput};
use winit::dpi::PhysicalSize;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::clock::Clock;
use crate::storage::Saver;

/// One window event, as queued by the event-loop thread.
#[derive(Debug)]
pub struct Input {
    /// The event in the app's terms, stamped on arrival (a touch can be a move and a press).
    pub timed: Vec<TimedInput>,
    /// egui's view of the same event, plus the window state after it.
    pub raw: egui::RawInput,
}

/// Window actions only the event-loop thread may perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    ToggleFullscreen,
    Minimize,
    Close,
}

/// Messages from the render thread to the event loop.
pub enum ToEventLoop {
    /// The first frame is on screen: the window can be shown without a blank flash.
    FirstFramePresented,
    PlatformOutput(Box<egui::PlatformOutput>),
    Command(Command),
}

impl std::fmt::Debug for ToEventLoop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToEventLoop::FirstFramePresented => f.write_str("FirstFramePresented"),
            ToEventLoop::PlatformOutput(_) => f.write_str("PlatformOutput(..)"),
            ToEventLoop::Command(command) => f.debug_tuple("Command").field(command).finish(),
        }
    }
}

#[derive(Debug, Default)]
struct Queue {
    inputs: Vec<Input>,
    resize: Option<PhysicalSize<u32>>,
    system_theme: ThemeChange,
    redraw: bool,
    repaint_at: Option<Instant>,
    quit: bool,
}

/// State shared between the event loop and the render thread.
#[derive(Debug, Default)]
pub struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        // Nothing in `Queue` can be left inconsistent by a panic.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut Queue)) {
        change(&mut self.lock());
        self.wake.notify_one();
    }

    pub fn push(&self, input: Input) {
        self.update(|q| q.inputs.push(input));
    }

    pub fn resize(&self, size: PhysicalSize<u32>) {
        self.update(|q| q.resize = Some(size));
    }

    pub fn set_system_theme(&self, theme: Option<ResolvedTheme>) {
        self.update(|q| q.system_theme = ThemeChange::To(theme));
    }

    pub fn request_redraw(&self) {
        self.update(|q| q.redraw = true);
    }

    pub fn request_repaint_after(&self, delay: Duration) {
        let Some(at) = Instant::now().checked_add(delay) else {
            return; // "never"
        };
        self.update(|q| q.repaint_at = Some(q.repaint_at.map_or(at, |current| current.min(at))));
    }

    pub fn quit(&self) {
        self.update(|q| q.quit = true);
    }

    /// Blocks until there is something to do.
    fn wait(&self) -> Work {
        let mut q = self.lock();
        loop {
            if q.quit
                || q.redraw
                || !q.inputs.is_empty()
                || q.resize.is_some()
                || q.system_theme != ThemeChange::None
            {
                break;
            }
            match q.repaint_at {
                Some(at) => {
                    let now = Instant::now();
                    if at <= now {
                        break;
                    }
                    q = self
                        .wake
                        .wait_timeout(q, at - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
                None => q = self.wake.wait(q).unwrap_or_else(PoisonError::into_inner),
            }
        }
        q.redraw = false;
        q.repaint_at = None;
        Work {
            inputs: std::mem::take(&mut q.inputs),
            resize: q.resize.take(),
            system_theme: std::mem::take(&mut q.system_theme),
            quit: q.quit,
        }
    }
}

/// A change of the OS colour scheme (which may become unknown).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ThemeChange {
    #[default]
    None,
    To(Option<ResolvedTheme>),
}

struct Work {
    inputs: Vec<Input>,
    resize: Option<PhysicalSize<u32>>,
    system_theme: ThemeChange,
    quit: bool,
}

/// Everything the render thread owns.
pub struct Renderer {
    pub ctx: egui::Context,
    pub painter: Painter,
    pub app: KeyTesterApp,
    pub window: Arc<Window>,
    pub clock: Clock,
    pub saver: Saver,
    pub proxy: EventLoopProxy<crate::UserEvent>,
    pub shared: Arc<Shared>,
    /// The window state from the latest event (size, scale, focus, modifiers).
    pub base_input: egui::RawInput,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("app", &self.app)
            .finish_non_exhaustive()
    }
}

impl Renderer {
    pub fn spawn(self) -> std::io::Result<JoinHandle<()>> {
        std::thread::Builder::new()
            .name("render".to_owned())
            .spawn(move || self.run())
    }

    fn run(mut self) {
        let mut size = self.window.inner_size();
        let mut presented = false;
        // Texture changes from frames that were not painted (minimized window).
        let mut pending_textures = egui::TexturesDelta::default();
        loop {
            let work = self.shared.wait();
            if work.quit {
                break;
            }
            if let ThemeChange::To(theme) = work.system_theme {
                self.app.set_system_theme(theme);
            }
            if let Some(new_size) = work.resize {
                size = new_size;
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }

            let raw = self.route_input(work.inputs);
            let now = self.clock.now();
            let mut raw = raw;
            raw.time = Some(Clock::seconds(now));

            let mut commands = Vec::new();
            let app = &mut self.app;
            let output = self.ctx.run_ui(raw, |ui| {
                app.ui(ui, now);
                window_shortcuts(ui.ctx(), &mut commands);
            });
            if let Some(state) = self.app.take_state_to_persist() {
                self.saver.save(state);
            }

            let egui::FullOutput {
                platform_output,
                textures_delta,
                shapes,
                pixels_per_point,
                viewport_output,
            } = output;
            pending_textures.append(textures_delta);
            if size.width > 0 && size.height > 0 {
                let clipped = self.ctx.tessellate(shapes, pixels_per_point);
                let clear = self.app.canvas_color().to_normalized_gamma_f32();
                self.painter.paint_and_update_textures(
                    ViewportId::ROOT,
                    pixels_per_point,
                    clear,
                    &clipped,
                    &mut pending_textures,
                    Vec::new(),
                    &self.window,
                );
                pending_textures = egui::TexturesDelta::default();
                if !presented {
                    presented = true;
                    if !self.send(ToEventLoop::FirstFramePresented) {
                        break;
                    }
                }
            }

            if !self.send(ToEventLoop::PlatformOutput(Box::new(platform_output))) {
                break;
            }
            for command in commands {
                if !self.send(ToEventLoop::Command(command)) {
                    break;
                }
            }
            if let Some(viewport) = viewport_output.get(&ViewportId::ROOT) {
                self.shared.request_repaint_after(viewport.repaint_delay);
            }
        }

        // Save anything the last frames changed, then wait for the writer.
        if let Some(state) = self.app.take_state_to_persist() {
            self.saver.save(state);
        }
        self.saver.finish();
        self.painter.destroy();
    }

    /// Gives queued events to the app in arrival order, and collects for egui those
    /// the app did not consume.
    fn route_input(&mut self, inputs: Vec<Input>) -> egui::RawInput {
        let mut events = Vec::new();
        for input in inputs {
            let mut raw = input.raw;
            // Every part goes to the app; if it consumed any, egui sees none of them.
            let mut consumed = false;
            for timed in &input.timed {
                consumed |= self.app.handle_input(timed) == Routing::Consumed;
            }
            let new_events = std::mem::take(&mut raw.events);
            if !consumed {
                events.extend(new_events);
            }
            self.base_input = raw;
        }
        let mut raw = self.base_input.clone();
        raw.events = events;
        // Files are dropped once, not on every following frame.
        self.base_input.dropped_files.clear();
        raw
    }

    /// Returns `false` once the event loop has gone away.
    fn send(&self, message: ToEventLoop) -> bool {
        self.proxy
            .send_event(crate::UserEvent::Render(message))
            .is_ok()
    }
}

/// The desktop window shortcuts of the original (Electron's default menu): full
/// screen, minimize, close and quit. Like there, a page that handles a key itself
/// (the keyboard tester handles them all) keeps it from reaching these.
fn window_shortcuts(ctx: &egui::Context, commands: &mut Vec<Command>) {
    let fullscreen = if cfg!(target_os = "macos") {
        KeyboardShortcut::new(Modifiers::CTRL | Modifiers::MAC_CMD, Key::F)
    } else {
        KeyboardShortcut::new(Modifiers::NONE, Key::F11)
    };
    ctx.input_mut(|input| {
        if input.consume_shortcut(&fullscreen) {
            commands.push(Command::ToggleFullscreen);
        }
        if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::M)) {
            commands.push(Command::Minimize);
        }
        if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::W)) {
            commands.push(Command::Close);
        }
        // Quit: Cmd+Q on macOS, Ctrl+Q on Linux; Windows uses Alt+F4 (handled by the OS).
        if !cfg!(windows)
            && input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Q))
        {
            commands.push(Command::Close);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_returns_queued_work_in_order() {
        let shared = Shared::default();
        shared.resize(PhysicalSize::new(10, 20));
        shared.push(Input {
            timed: Vec::new(),
            raw: egui::RawInput {
                events: vec![egui::Event::PointerGone],
                ..Default::default()
            },
        });
        shared.push(Input {
            timed: Vec::new(),
            raw: egui::RawInput::default(),
        });
        let work = shared.wait();
        assert_eq!(work.inputs.len(), 2);
        assert_eq!(work.inputs[0].raw.events, [egui::Event::PointerGone]);
        assert_eq!(work.resize, Some(PhysicalSize::new(10, 20)));
        assert!(!work.quit);
    }

    #[test]
    fn wait_honours_repaint_deadlines() {
        let shared = Shared::default();
        let before = Instant::now();
        shared.request_repaint_after(Duration::from_millis(30));
        shared.request_repaint_after(Duration::from_millis(5));
        shared.request_repaint_after(Duration::MAX);
        let after = Instant::now();
        // The earliest request wins; an overflowing one is ignored.
        let due = shared.lock().repaint_at.expect("deadline");
        assert!(
            due >= before + Duration::from_millis(5),
            "{:?}",
            due - before
        );
        assert!(
            due <= after + Duration::from_millis(5),
            "{:?}",
            due - before
        );
        // `wait` never returns before the deadline (how late it returns depends on
        // the scheduler, so there is no upper bound here).
        let work = shared.wait();
        assert!(Instant::now() >= due);
        assert_eq!(work.inputs.len(), 0);
        assert_eq!(shared.lock().repaint_at, None);
    }

    #[test]
    fn wait_wakes_on_input_from_another_thread() {
        let shared = Arc::new(Shared::default());
        let sender = Arc::clone(&shared);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            sender.quit();
        });
        let work = shared.wait();
        assert!(work.quit);
        thread.join().expect("join");
    }
}
