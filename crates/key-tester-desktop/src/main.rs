//! Key Tester for the desktop: a native window (winit) drawn with egui on wgpu.
//!
//! Threads:
//! * **main** — the winit event loop. It stamps every input event with the time it
//!   arrived, translates it, and queues it for the render thread. It also owns the
//!   window, so it applies cursor changes, clipboard output and window commands.
//! * **render** — runs the app and egui on queued input, then paints and presents
//!   with vsync ([`render`]).
//! * **state-writer** — saves state to disk off the frame path ([`storage`]).
//!
//! Panics abort in release builds (see the workspace profile); the code returns
//! errors instead of panicking for everything that can fail at run time.

// Release builds on Windows are GUI programs (no console window).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;
mod clock;
mod electron_import;
mod icon;
mod input;
mod keymap;
mod render;
mod storage;
mod system_theme;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread::JoinHandle;

use egui::ViewportId;
use egui_wgpu::winit::Painter;
use egui_wgpu::{RendererOptions, SurfaceConfig, WgpuConfiguration, WgpuSetup};
use egui_winit::accesskit_winit::WindowEvent as AccessKitEvent;
use key_tester_core::Tool;
use key_tester_core::persist::PersistedState;
use key_tester_ui::{AppConfig, HourCycle, KeyTesterApp, PointerTiming};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Fullscreen, Window, WindowId};

use crate::clock::Clock;
use crate::render::{Command, Input, Renderer, Shared, ToEventLoop};
use crate::storage::{Saver, Source, StateFile};

/// The Electron window's size limits.
const WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 860.0);
const MIN_WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(860.0, 600.0);
/// Folder name under the per-user config directory: the Electron app's `productName`,
/// so the data lives where the Electron build kept its own.
const APP_DIR_NAME: &str = "Key Tester";

/// Events delivered to the event loop from other threads.
#[derive(Debug)]
pub enum UserEvent {
    Render(ToEventLoop),
    AccessKit(egui_winit::accesskit_winit::Event),
    SystemTheme(Option<key_tester_core::ResolvedTheme>),
}

impl From<egui_winit::accesskit_winit::Event> for UserEvent {
    fn from(event: egui_winit::accesskit_winit::Event) -> Self {
        UserEvent::AccessKit(event)
    }
}

fn main() -> ExitCode {
    let options = match cli::parse(std::env::args_os().skip(1)) {
        Ok(cli::Command::Run(options)) => options,
        Ok(cli::Command::Help) => {
            print!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(cli::Command::Version) => {
            println!("key-tester {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("key-tester: {message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };

    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,key_tester=info"),
    )
    .init();

    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            log::error!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &cli::Options) -> Result<(), Box<dyn Error>> {
    let clock = Clock::new();
    let base_dirs = directories::BaseDirs::new();
    let config_dir = base_dirs.as_ref().map(|dirs| dirs.config_dir().to_owned());
    let chosen_dir = options.data_dir.clone().or_else(|| {
        std::env::var_os("KEY_TESTER_DATA_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    });
    let is_default_dir = chosen_dir.is_none();
    let data_dir = if let Some(dir) = chosen_dir {
        dir
    } else {
        let config = config_dir
            .clone()
            .ok_or("could not determine the home directory")?;
        config.join(APP_DIR_NAME)
    };

    let file = StateFile::new(&data_dir);
    let startup = file.load(|| {
        if !options.import {
            return None;
        }
        // The packaged Electron app used this same folder; the development build
        // used `<config>/key-tester`.
        let dev_config = if is_default_dir {
            config_dir.as_deref()
        } else {
            None
        };
        electron_import::import_first(&electron_import::candidate_dirs(&data_dir, dev_config))
    });
    for warning in &startup.warnings {
        log::warn!("{warning}");
    }
    match &startup.source {
        Source::Saved => log::info!("loaded {}", file.path().display()),
        Source::Electron(from) => {
            log::info!("imported data from the Electron app ({})", from.display());
        }
        Source::Fresh => log::info!("no saved data; starting fresh in {}", data_dir.display()),
    }

    let saver = Saver::spawn(file, startup.writable)?;
    if matches!(startup.source, Source::Electron(_)) {
        // Save the import right away so it is not repeated.
        saver.save(startup.state.clone());
    }

    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    let mut host = Host {
        clock,
        proxy: event_loop.create_proxy(),
        pending: Some(Pending {
            state: startup.state,
            saver,
            page: options.page,
        }),
        running: None,
        error: None,
    };
    event_loop.run_app(&mut host)?;
    match host.error {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

/// What the window needs once the event loop is ready.
struct Pending {
    state: PersistedState,
    saver: Saver,
    page: Tool,
}

struct Running {
    window: Arc<Window>,
    egui: egui_winit::State,
    ctx: egui::Context,
    shared: Arc<Shared>,
    render_thread: Option<JoinHandle<()>>,
}

struct Host {
    clock: Clock,
    proxy: EventLoopProxy<UserEvent>,
    pending: Option<Pending>,
    running: Option<Running>,
    error: Option<String>,
}

impl Host {
    fn start(
        &mut self,
        event_loop: &ActiveEventLoop,
        pending: Pending,
    ) -> Result<Running, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("Key Tester")
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE)
            // Shown after the first frame is presented (and required by AccessKit).
            .with_visible(false)
            .with_window_icon(icon::window_icon());
        let attributes = with_app_id(attributes);
        let window = Arc::new(event_loop.create_window(attributes)?);

        let ctx = egui::Context::default();
        let mut egui = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        egui.init_accesskit(event_loop, &window, self.proxy.clone());

        let config = WgpuConfiguration {
            // Vsync with a single frame in flight: frames follow the display (the
            // refresh-rate test relies on that) with the least input-to-photon delay.
            surface: SurfaceConfig {
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: Some(1),
            },
            wgpu_setup: WgpuSetup::from_display_handle(event_loop.owned_display_handle()),
            ..WgpuConfiguration::default()
        };
        let mut painter = pollster::block_on(Painter::new(
            ctx.clone(),
            config,
            false,
            RendererOptions::default(),
        ));
        // Created here: some platforms (macOS) need surfaces made on the main thread.
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(Arc::clone(&window))))
            .map_err(|err| format!("could not set up graphics: {err}"))?;
        if let Some(side) = painter.max_texture_side() {
            egui.set_max_texture_side(side);
        }
        if let Some(info) = painter.render_state().map(|rs| rs.adapter.get_info()) {
            log::info!("rendering with {} ({:?})", info.name, info.backend);
        }

        let system_theme = system_theme::from_window(&window);
        let app = KeyTesterApp::new(
            &ctx,
            AppConfig {
                persisted: pending.state,
                system_theme,
                route: pending.page,
                version: env!("CARGO_PKG_VERSION").to_owned(),
                hour_cycle: hour_cycle(),
                seed: fastrand::u64(..),
                wall_clock: Box::new(clock::wall_clock_millis),
                pointer_timing: PointerTiming::Native,
            },
        );

        let shared = Arc::new(Shared::default());
        let repaint = Arc::clone(&shared);
        ctx.set_request_repaint_callback(move |info| repaint.request_repaint_after(info.delay));
        let base_input = egui.take_egui_input(&window);
        let render_thread = Renderer {
            ctx: ctx.clone(),
            painter,
            app,
            window: Arc::clone(&window),
            clock: self.clock,
            saver: pending.saver,
            proxy: self.proxy.clone(),
            shared: Arc::clone(&shared),
            base_input,
        }
        .spawn()?;
        shared.request_redraw();
        if system_theme.is_none() {
            system_theme::watch_platform_setting(self.proxy.clone());
        }

        Ok(Running {
            window,
            egui,
            ctx,
            shared,
            render_thread: Some(render_thread),
        })
    }

    /// Stops the render thread (which saves pending state) and leaves the event loop.
    fn shut_down(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(mut running) = self.running.take() {
            running.shared.quit();
            if let Some(thread) = running.render_thread.take()
                && thread.join().is_err()
            {
                self.error
                    .get_or_insert_with(|| "the render thread panicked".to_owned());
            }
        }
        event_loop.exit();
    }

    fn command(&mut self, event_loop: &ActiveEventLoop, command: Command) {
        let Some(running) = &self.running else {
            return;
        };
        match command {
            Command::ToggleFullscreen => {
                let fullscreen = running
                    .window
                    .fullscreen()
                    .is_none()
                    .then_some(Fullscreen::Borderless(None));
                running.window.set_fullscreen(fullscreen);
            }
            Command::Minimize => running.window.set_minimized(true),
            Command::Close => self.shut_down(event_loop),
        }
    }
}

impl ApplicationHandler<UserEvent> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        match self.start(event_loop, pending) {
            Ok(running) => self.running = Some(running),
            Err(err) => {
                self.error = Some(err.to_string());
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Stamp first: this is when the OS handed the event to us.
        let at = self.clock.now();
        let Some(running) = self.running.as_mut() else {
            return;
        };
        match &event {
            WindowEvent::CloseRequested => {
                self.shut_down(event_loop);
                return;
            }
            WindowEvent::RedrawRequested => {
                running.shared.request_redraw();
                return;
            }
            WindowEvent::Resized(size) => running.shared.resize(*size),
            WindowEvent::ThemeChanged(theme) => {
                running
                    .shared
                    .set_system_theme(Some(system_theme::from_winit(*theme)));
            }
            _ => {}
        }
        let _ = running.egui.on_window_event(&running.window, &event);
        let raw = running.egui.take_egui_input(&running.window);
        let timed = input::translate(&event, &raw.events, at);
        running.shared.push(Input { timed, raw });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Render(ToEventLoop::Command(command)) => self.command(event_loop, command),
            UserEvent::Render(ToEventLoop::FirstFramePresented) => {
                if let Some(running) = &self.running {
                    running.window.set_visible(true);
                }
            }
            UserEvent::Render(ToEventLoop::PlatformOutput(output)) => {
                if let Some(running) = self.running.as_mut() {
                    running.egui.handle_platform_output_with_event_loop(
                        &running.window,
                        event_loop,
                        *output,
                    );
                }
            }
            UserEvent::SystemTheme(theme) => {
                if let Some(running) = &self.running {
                    running.shared.set_system_theme(theme);
                }
            }
            UserEvent::AccessKit(event) => {
                let Some(running) = self.running.as_mut() else {
                    return;
                };
                match event.window_event {
                    AccessKitEvent::InitialTreeRequested => {
                        running.ctx.enable_accesskit();
                        running.shared.request_redraw();
                    }
                    AccessKitEvent::ActionRequested(request) => {
                        running.egui.on_accesskit_action_request(request);
                        let raw = running.egui.take_egui_input(&running.window);
                        running.shared.push(Input {
                            timed: Vec::new(),
                            raw,
                        });
                    }
                    AccessKitEvent::AccessibilityDeactivated => running.ctx.disable_accesskit(),
                }
            }
        }
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.shut_down(event_loop);
    }
}

/// The locale's clock convention for history times. Chromium falls back to `en-US`
/// when the system locale is unset or "C".
fn hour_cycle() -> HourCycle {
    let locale = sys_locale::get_locale().filter(|l| !l.is_empty() && l != "C" && l != "POSIX");
    HourCycle::for_locale(locale.as_deref().unwrap_or("en-US"))
}

/// Names the window after the app so desktop environments match it to its launcher
/// (the `.desktop` file is `key-tester.desktop`).
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn with_app_id(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    let attributes = winit::platform::x11::WindowAttributesExtX11::with_name(
        attributes,
        "key-tester",
        "key-tester",
    );
    winit::platform::wayland::WindowAttributesExtWayland::with_name(
        attributes,
        "key-tester",
        "key-tester",
    )
}

#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
fn with_app_id(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    attributes
}
