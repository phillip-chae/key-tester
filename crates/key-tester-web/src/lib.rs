//! Key Tester in the browser: the same [`KeyTesterApp`] as the desktop build, hosted
//! by eframe on a `<canvas>` (WebGL 2).
//!
//! * **Input.** The measurements take their input from DOM listeners on `window` in the
//!   capture phase, so the app sees every key and pointer event first and stamps it
//!   with `performance.now()`, as the original handlers did. Events the app consumes
//!   (every key on the keyboard tester, the trigger key on the reaction timer) get
//!   `preventDefault()` and go no further, like the original; the rest also reach
//!   eframe, which drives the widgets.
//! * **Storage.** State lives in `localStorage` under the original keys and formats,
//!   so data saved by the React build is picked up unchanged (same origin).
//! * **Routes.** The original hash routes (`#/click-speed`) are kept in sync both ways,
//!   including the back and forward buttons.

#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use egui::Pos2;
use key_tester_core::persist::PersistedState;
use key_tester_core::{ResolvedTheme, Timestamp, Tool};
use key_tester_ui::{
    AppConfig, HourCycle, InputEvent, KeyTesterApp, PointerTiming, Routing, TimedInput,
};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::*;

const CANVAS_ID: &str = "key-tester";
const DARK_QUERY: &str = "(prefers-color-scheme: dark)";

/// Starts the app when the module loads.
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    eframe::WebLogger::init(log::LevelFilter::Info)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let canvas: web_sys::HtmlCanvasElement = document
        .get_element_by_id(CANVAS_ID)
        .ok_or("no canvas")?
        .dyn_into()?;

    wasm_bindgen_futures::spawn_local(async move {
        let runner = eframe::WebRunner::new();
        let started = runner
            .start(
                canvas.clone(),
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(WebApp::new(&cc.egui_ctx)?))),
            )
            .await;
        match started {
            Ok(()) => {
                let _ = canvas.focus();
            }
            Err(err) => {
                log::error!("could not start: {err:?}");
                show_error("Key Tester could not start: this browser needs WebGL 2 enabled.");
            }
        }
        // The runner must live as long as the page.
        std::mem::forget(runner);
    });
    Ok(())
}

fn show_error(message: &str) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("error"))
    {
        element.set_text_content(Some(message));
        let _ = element.remove_attribute("hidden");
    }
}

/// `performance.now()`.
fn now() -> Timestamp {
    let millis = web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now());
    Timestamp::from_millis(millis)
}

/// The app and the input that arrived while it was busy.
struct Shared {
    app: RefCell<KeyTesterApp>,
    /// Events that arrived while a frame was running (focus changes can be
    /// dispatched synchronously from inside one); handled at the next frame.
    deferred: RefCell<Vec<TimedInput>>,
    ctx: egui::Context,
}

impl Shared {
    /// Gives an event to the app right away. Returns whether the app consumed it.
    fn handle(&self, input: TimedInput) -> bool {
        let routing = if let Ok(mut app) = self.app.try_borrow_mut() {
            app.handle_input(&input)
        } else {
            self.deferred.borrow_mut().push(input);
            Routing::ForwardToUi
        };
        self.ctx.request_repaint();
        routing == Routing::Consumed
    }
}

struct WebApp {
    shared: Rc<Shared>,
    storage: Option<web_sys::Storage>,
    /// What `localStorage` holds, to write only the keys that changed.
    written: HashMap<&'static str, String>,
    route: Tool,
}

impl WebApp {
    fn new(ctx: &egui::Context) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let window = web_sys::window().ok_or("no window")?;
        let storage = window.local_storage().ok().flatten();
        let loaded = PersistedState::from_local_storage(|key| {
            storage.as_ref()?.get_item(key).ok().flatten()
        });
        for issue in &loaded.issues {
            log::warn!("localStorage {issue}");
        }
        let written = loaded.state.to_local_storage().into_iter().collect();

        let route = initial_route(&window);
        let app = KeyTesterApp::new(
            ctx,
            AppConfig {
                persisted: loaded.state,
                system_theme: system_theme(&window),
                route,
                version: env!("CARGO_PKG_VERSION").to_owned(),
                hour_cycle: hour_cycle(),
                seed: seed(),
                wall_clock: Box::new(|| js_sys::Date::now() as i64),
                pointer_timing: PointerTiming::Browser,
            },
        );
        // Browser zoom (Ctrl +/-) applies to the page, as in the original.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);

        let shared = Rc::new(Shared {
            app: RefCell::new(app),
            deferred: RefCell::new(Vec::new()),
            ctx: ctx.clone(),
        });
        install_listeners(&window, &shared).map_err(|err| format!("{err:?}"))?;
        Ok(Self {
            shared,
            storage,
            written,
            route,
        })
    }

    fn persist(&mut self, state: &PersistedState) {
        let Some(storage) = &self.storage else {
            return;
        };
        for (key, value) in state.to_local_storage() {
            if self.written.get(key) == Some(&value) {
                continue;
            }
            match storage.set_item(key, &value) {
                Ok(()) => {
                    self.written.insert(key, value);
                }
                Err(err) => log::error!("could not save {key} to localStorage: {err:?}"),
            }
        }
    }
}

impl eframe::App for WebApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = now();
        let state = {
            let Ok(mut app) = self.shared.app.try_borrow_mut() else {
                return;
            };
            for input in self.shared.deferred.take() {
                app.handle_input(&input);
            }
            app.ui(ui, now);
            let route = app.route();
            if route != self.route {
                self.route = route;
                set_hash(route, false);
            }
            app.take_state_to_persist()
        };
        if let Some(state) = state {
            self.persist(&state);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.shared
            .app
            .try_borrow()
            .map_or([0.0; 4], |app| app.canvas_color().to_normalized_gamma_f32())
    }
}

/// The route in the URL. Anything else is replaced by the default route, like the
/// original's `<Route path="*">` redirect.
fn initial_route(window: &web_sys::Window) -> Tool {
    let hash = window.location().hash().unwrap_or_default();
    let tool = Tool::from_path(&hash);
    if hash.trim_start_matches('#') != tool.path() {
        set_hash(tool, true);
    }
    tool
}

/// Points the URL at a route: a new history entry, or a replacement for redirects.
fn set_hash(tool: Tool, replace: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let url = format!("#{}", tool.path());
    let result = if replace {
        window
            .history()
            .and_then(|h| h.replace_state_with_url(&JsValue::NULL, "", Some(&url)))
    } else {
        window.location().set_hash(&url)
    };
    if let Err(err) = result {
        log::warn!("could not update the URL: {err:?}");
    }
}

fn system_theme(window: &web_sys::Window) -> Option<ResolvedTheme> {
    let query = window.match_media(DARK_QUERY).ok().flatten()?;
    Some(if query.matches() {
        ResolvedTheme::Dark
    } else {
        ResolvedTheme::Light
    })
}

/// The browser locale's clock convention, from `Intl`.
fn hour_cycle() -> HourCycle {
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into());
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &options);
    let cycle = js_sys::Reflect::get(&format.resolved_options(), &"hourCycle".into())
        .ok()
        .and_then(|v| v.as_string());
    match cycle.as_deref() {
        Some("h11" | "h12") => HourCycle::H12,
        Some(_) => HourCycle::H23,
        None => HourCycle::default(),
    }
}

fn seed() -> u64 {
    let high = (js_sys::Math::random() * 4_294_967_296.0) as u64;
    let low = (js_sys::Math::random() * 4_294_967_296.0) as u64;
    (high << 32) | low
}

/// Registers a listener for the page's lifetime.
fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &web_sys::EventTarget,
    name: &str,
    capture: bool,
    handler: impl FnMut(E) + 'static,
) -> Result<(), JsValue> {
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let options = web_sys::AddEventListenerOptions::new();
    options.set_capture(capture);
    target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        closure.as_ref().unchecked_ref(),
        &options,
    )?;
    closure.forget();
    Ok(())
}

/// Position in the canvas, in CSS pixels (egui points).
fn canvas_pos(event: &web_sys::MouseEvent) -> Pos2 {
    let origin = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(CANVAS_ID))
        .map(|canvas| canvas.get_bounding_client_rect())
        .map_or(Pos2::ZERO, |rect| {
            Pos2::new(rect.left() as f32, rect.top() as f32)
        });
    Pos2::new(
        event.client_x() as f32 - origin.x,
        event.client_y() as f32 - origin.y,
    )
}

fn install_listeners(window: &web_sys::Window, shared: &Rc<Shared>) -> Result<(), JsValue> {
    let target: &web_sys::EventTarget = window.as_ref();

    let s = Rc::clone(shared);
    listen(target, "keydown", true, move |e: web_sys::KeyboardEvent| {
        let input = InputEvent::KeyDown {
            code: e.code(),
            repeat: e.repeat(),
        };
        if s.handle(TimedInput::new(now(), input)) {
            e.prevent_default();
            e.stop_immediate_propagation();
        }
    })?;

    let s = Rc::clone(shared);
    listen(target, "keyup", true, move |e: web_sys::KeyboardEvent| {
        if s.handle(TimedInput::new(now(), InputEvent::KeyUp { code: e.code() })) {
            e.prevent_default();
            e.stop_immediate_propagation();
        }
    })?;

    // The original measured `mousemove` (React's `onMouseMove`).
    let s = Rc::clone(shared);
    listen(target, "mousemove", true, move |e: web_sys::MouseEvent| {
        s.handle(TimedInput::new(
            now(),
            InputEvent::PointerMoved {
                pos: canvas_pos(&e),
            },
        ));
    })?;

    for (name, pressed) in [("pointerdown", true), ("pointerup", false)] {
        let s = Rc::clone(shared);
        listen(target, name, true, move |e: web_sys::PointerEvent| {
            let input = InputEvent::PointerButton {
                pos: canvas_pos(&e),
                primary: e.button() == 0,
                pressed,
            };
            s.handle(TimedInput::new(now(), input));
        })?;
    }

    if let Some(root) = window.document().and_then(|d| d.document_element()) {
        let s = Rc::clone(shared);
        listen(
            root.as_ref(),
            "mouseleave",
            false,
            move |_: web_sys::MouseEvent| {
                s.handle(TimedInput::new(now(), InputEvent::PointerLeft));
            },
        )?;
    }

    let s = Rc::clone(shared);
    listen(target, "blur", false, move |_: web_sys::Event| {
        s.handle(TimedInput::new(now(), InputEvent::FocusLost));
    })?;

    // Back / forward, or an edited URL.
    let s = Rc::clone(shared);
    listen(target, "hashchange", false, move |_: web_sys::Event| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let hash = window.location().hash().unwrap_or_default();
        let tool = Tool::from_path(&hash);
        if hash.trim_start_matches('#') != tool.path() {
            set_hash(tool, true);
        }
        if let Ok(mut app) = s.app.try_borrow_mut() {
            app.navigate(tool);
        }
        s.ctx.request_repaint();
    })?;

    if let Some(query) = window.match_media(DARK_QUERY).ok().flatten() {
        let s = Rc::clone(shared);
        listen(
            query.as_ref(),
            "change",
            false,
            move |e: web_sys::MediaQueryListEvent| {
                let theme = if e.matches() {
                    ResolvedTheme::Dark
                } else {
                    ResolvedTheme::Light
                };
                if let Ok(mut app) = s.app.try_borrow_mut() {
                    app.set_system_theme(Some(theme));
                }
                s.ctx.request_repaint();
            },
        )?;
    }
    Ok(())
}
