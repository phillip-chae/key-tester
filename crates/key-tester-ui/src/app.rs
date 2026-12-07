//! The application: state, input routing and the frame layout (`AppShell`).

use egui::{
    Area, Color32, CornerRadius, Id, Order, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder, Vec2,
};
use key_tester_core::persist::PersistedState;
use key_tester_core::{ResolvedTheme, Timestamp, Tool};

use crate::anim::{
    CubicBezier, Presence, PresenceMotion, SIDEBAR_SPRING, spring, tween, tween_color,
};
use crate::input::{Routing, TimedInput};
use crate::pages::click_speed::ClickSpeedPage;
use crate::pages::keyboard::KeyboardPage;
use crate::pages::polling::{PointerTiming, PollingPage};
use crate::pages::reaction::ReactionPage;
use crate::pages::refresh::RefreshPage;
use crate::pages::{Env, Store};
use crate::shell::{
    MOBILE_SIDEBAR_WIDTH, SIDEBAR_WIDTH, backdrop_color, sidebar, sidebar_natural_height,
    theme_toggle, theme_toggle_size,
};
use crate::text::{TextSpec, galley, install_fonts};
use crate::theme::Palette;
use crate::timefmt::HourCycle;
use crate::widgets::{Button, ButtonSize, ButtonVariant, Icon, tooltip, update_focus_visible};

/// Tailwind's `md` breakpoint.
const MD: f32 = 768.0;
/// Tailwind's `lg` breakpoint.
const LG: f32 = 1024.0;
/// `max-w-7xl`.
const MAX_WIDTH: f32 = 1280.0;
const TOP_BAR_HEIGHT: f32 = 40.0;
const TOP_BAR_GAP: f32 = 16.0;
/// `body { transition: background-color 0.4s ease }`.
const CANVAS_TRANSITION: f64 = 0.4;

/// Everything a host provides at start-up.
pub struct AppConfig {
    /// Saved state (theme, sidebar, histories).
    pub persisted: PersistedState,
    /// The OS colour scheme, if known.
    pub system_theme: Option<ResolvedTheme>,
    /// The page to open (from the URL on the web).
    pub route: Tool,
    /// Shown under the navigation (`v0.1.0`).
    pub version: String,
    pub hour_cycle: HourCycle,
    /// Seed for the reaction delay and history ids.
    pub seed: u64,
    /// `Date.now()`.
    pub wall_clock: Box<dyn Fn() -> i64 + Send>,
    pub pointer_timing: PointerTiming,
}

impl std::fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppConfig")
            .field("persisted", &self.persisted)
            .field("system_theme", &self.system_theme)
            .field("route", &self.route)
            .field("version", &self.version)
            .field("hour_cycle", &self.hour_cycle)
            .field("pointer_timing", &self.pointer_timing)
            .finish_non_exhaustive()
    }
}

/// The pages; each is reset when it is (re)mounted, like React component state.
#[derive(Default)]
struct Pages {
    reaction: ReactionPage,
    keyboard: KeyboardPage,
    click: ClickSpeedPage,
    polling: PollingPage,
    refresh: RefreshPage,
}

impl Pages {
    fn reset(&mut self, tool: Tool) {
        match tool {
            Tool::ReactionTimer => self.reaction = ReactionPage::default(),
            Tool::KeyboardTester => self.keyboard = KeyboardPage::default(),
            Tool::ClickSpeed => self.click = ClickSpeedPage::default(),
            Tool::PollingRate => self.polling = PollingPage::default(),
            Tool::RefreshRate => self.refresh = RefreshPage::default(),
        }
    }
}

/// The Key Tester application, independent of the windowing host.
///
/// Per frame the host:
/// 1. passes every keyboard and pointer event to [`Self::handle_input`] as it arrives,
///    forwarding it to egui only when told to;
/// 2. runs egui with [`Self::ui`];
/// 3. saves [`Self::take_state_to_persist`] when it returns something.
pub struct KeyTesterApp {
    store: Store,
    system_theme: Option<ResolvedTheme>,
    /// The current location (`#/reaction-timer`).
    route: Tool,
    /// The page actually mounted: during a page transition the old page stays
    /// mounted (and receives input) until it has animated out.
    page: Presence<Tool>,
    pages: Pages,
    version: String,
    pointer_timing: PointerTiming,
    /// What covered the page last frame (popover, dialog, mobile sidebar).
    blockers: Vec<Rect>,
    /// Whether the viewport is narrower than `md` (the sidebar is an overlay).
    mobile: bool,
}

impl std::fmt::Debug for KeyTesterApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyTesterApp")
            .field("route", &self.route)
            .field("mounted", &self.page.shown())
            .field("theme", &self.store.state.theme)
            .finish_non_exhaustive()
    }
}

impl KeyTesterApp {
    pub fn new(ctx: &egui::Context, config: AppConfig) -> Self {
        install_fonts(ctx);
        configure_context(ctx);
        let AppConfig {
            persisted,
            system_theme,
            route,
            version,
            hour_cycle,
            seed,
            wall_clock,
            pointer_timing,
        } = config;
        Self {
            store: Store {
                state: persisted,
                dirty: false,
                rng: fastrand::Rng::with_seed(seed),
                wall_clock,
                hour_cycle,
            },
            system_theme,
            route,
            page: Presence::new(route),
            pages: Pages::default(),
            version,
            pointer_timing,
            blockers: Vec::new(),
            mobile: false,
        }
    }

    /// The page the user is on.
    pub fn route(&self) -> Tool {
        self.route
    }

    /// Navigates to a page (a link click, or the browser's back button on the web).
    pub fn navigate(&mut self, tool: Tool) {
        self.route = tool;
    }

    pub fn set_system_theme(&mut self, theme: Option<ResolvedTheme>) {
        self.system_theme = theme;
    }

    pub fn resolved_theme(&self) -> ResolvedTheme {
        self.store.state.theme.resolve(self.system_theme)
    }

    /// The window background for the current theme.
    pub fn canvas_color(&self) -> Color32 {
        Palette::for_theme(self.resolved_theme()).canvas
    }

    /// Whether a measurement needs a frame on every display refresh. Hosts keep
    /// presenting with vsync then, so frame times follow the display.
    pub fn wants_continuous_frames(&self) -> bool {
        match self.page.shown() {
            Tool::PollingRate => self.pages.polling.wants_continuous_frames(),
            Tool::RefreshRate => self.pages.refresh.wants_continuous_frames(),
            _ => false,
        }
    }

    /// Returns the state to save if it changed since the last call.
    pub fn take_state_to_persist(&mut self) -> Option<PersistedState> {
        std::mem::take(&mut self.store.dirty).then(|| self.store.state.clone())
    }

    /// Handles one raw input event as soon as it arrives. The result says whether
    /// the host should also give it to egui.
    pub fn handle_input(&mut self, input: &TimedInput) -> Routing {
        // A press outside the mobile sidebar lands on its backdrop, which egui handles;
        // nothing else needs to see it.
        let blockers = &self.blockers;
        let store = &mut self.store;
        match self.page.shown() {
            Tool::ReactionTimer => self.pages.reaction.handle_input(input, store, blockers),
            Tool::KeyboardTester => self.pages.keyboard.handle_input(input),
            Tool::ClickSpeed => self.pages.click.handle_input(input, store, blockers),
            Tool::PollingRate => self.pages.polling.handle_input(input, store, blockers),
            Tool::RefreshRate => self.pages.refresh.handle_input(input),
        }
    }

    /// The earliest time something changes without input (the reaction cue, the end of
    /// a click run or cooldown, the countdown tick).
    fn next_deadline(&self, now: Timestamp) -> Option<Timestamp> {
        match self.page.shown() {
            Tool::ReactionTimer => self.pages.reaction.next_deadline(),
            Tool::ClickSpeed => self.pages.click.next_deadline(now),
            _ => None,
        }
    }

    /// Advances time-driven state to the frame's time.
    fn frame_start(&mut self, now: Timestamp) {
        let store = &mut self.store;
        match self.page.shown() {
            Tool::ReactionTimer => self.pages.reaction.frame_start(now),
            Tool::ClickSpeed => self.pages.click.frame_start(now, store),
            Tool::PollingRate => self.pages.polling.frame_start(now, store),
            Tool::RefreshRate => self.pages.refresh.frame_start(now, store),
            Tool::KeyboardTester => {}
        }
    }

    /// Draws one frame. `now` is the frame's time on the same clock as input events.
    pub fn ui(&mut self, ui: &mut Ui, now: Timestamp) {
        let ctx = ui.ctx().clone();
        update_focus_visible(&ctx);
        self.frame_start(now);

        let pal = Palette::for_theme(self.resolved_theme());
        let canvas = tween_color(
            &ctx,
            Id::unique("canvas"),
            pal.canvas,
            CANVAS_TRANSITION,
            CubicBezier::EASE,
        );
        set_visuals(&ctx, &pal);
        let viewport = ui.max_rect();
        ui.painter().rect_filled(viewport, 0.0, canvas);

        let width = viewport.width();
        self.mobile = width < MD;
        let wide = width >= LG;
        if self.store.state.sidebar_open.is_none() {
            // No saved preference: open on desktop, closed on small screens. The
            // original saved the result straight away.
            self.store.state.sidebar_open = Some(!self.mobile);
            self.store.dirty = true;
        }
        let sidebar_open = self.store.state.sidebar_open.unwrap_or(true);

        let pad = if self.mobile { 16.0 } else { 24.0 };
        let gap = pad;
        let container_w = width.min(MAX_WIDTH);
        let container_left = viewport.left() + ((width - container_w) / 2.0).max(0.0);
        let sidebar_w = spring(
            &ctx,
            Id::unique("sidebar-width"),
            if sidebar_open { SIDEBAR_WIDTH } else { 0.0 },
            None,
            &SIDEBAR_SPRING,
        );
        let column_left = if self.mobile {
            container_left + pad
        } else {
            container_left + pad + sidebar_w + gap
        };
        let column_w = (container_left + container_w - pad - column_left).max(0.0);
        let fill_height = (viewport.height() - 2.0 * pad - TOP_BAR_HEIGHT - TOP_BAR_GAP).max(0.0);

        let mut blockers = Vec::new();
        let mut navigate_to = None;

        // Page transition: the old page animates out before the new one mounts.
        let before = self.page.shown();
        let (shown, visibility) = self
            .page
            .update(&ctx, self.route, |_| PresenceMotion::Slide {
                seconds: 0.22,
                easing: CubicBezier::GLASS,
                enter_dy: 8.0,
                exit_dy: -8.0,
            });
        if shown != before {
            self.pages.reset(shown);
        }

        let mut toggle_sidebar = false;
        let mut theme_choice = None;
        ScrollArea::vertical()
            .id_salt("page-scroll")
            .auto_shrink(false)
            .show_viewport(ui, |ui, _visible| {
                let origin = ui.min_rect().min;
                let top = origin.y + pad;

                // Top bar: sidebar toggle, title when the sidebar is closed, theme switch.
                let toggle_rect =
                    Rect::from_min_size(Pos2::new(column_left, top), Vec2::splat(TOP_BAR_HEIGHT));
                let toggle = Button::new(ButtonVariant::Secondary, ButtonSize::Icon)
                    .icon(Icon::PanelLeft, 17.0)
                    .accessible_label("Toggle sidebar");
                let response = toggle.show(ui, Id::unique("sidebar-toggle"), toggle_rect, &pal);
                tooltip(ui, &response, "Toggle sidebar", &pal);
                if response.clicked() {
                    toggle_sidebar = true;
                }
                if !sidebar_open {
                    let title = galley(ui, "Key Tester", TextSpec::LG.bold().tight(), pal.ink);
                    let pos = Pos2::new(
                        toggle_rect.right() + 12.0,
                        toggle_rect.center().y - title.size().y / 2.0,
                    );
                    ui.painter().galley(pos, title, pal.ink);
                }
                let toggle_size = theme_toggle_size(ui);
                let theme_pos = Pos2::new(
                    column_left + column_w - toggle_size.x,
                    top + (TOP_BAR_HEIGHT - toggle_size.y) / 2.0,
                );
                theme_choice = theme_toggle(ui, theme_pos, self.store.state.theme, &pal);

                // The page.
                let page_top = top + TOP_BAR_HEIGHT + TOP_BAR_GAP + visibility.dy;
                let page_origin = Pos2::new(column_left, page_top);
                let mut env = Env {
                    pal,
                    now,
                    store: &mut self.store,
                    blockers: &mut blockers,
                    wide,
                };
                let page_height = ui
                    .scope(|ui| {
                        ui.multiply_opacity(visibility.opacity);
                        show_page(
                            &mut self.pages,
                            shown,
                            ui,
                            page_origin,
                            column_w,
                            fill_height,
                            self.pointer_timing,
                            &mut env,
                        )
                    })
                    .inner;
                let content_height =
                    pad + TOP_BAR_HEIGHT + TOP_BAR_GAP + page_height.max(fill_height) + pad;
                ui.allocate_rect(
                    Rect::from_min_size(origin, Vec2::new(viewport.width(), content_height)),
                    Sense::hover(),
                );
            });

        // The desktop sidebar is sticky: it stays put while the page scrolls.
        if !self.mobile && sidebar_w > 0.5 {
            let card = Rect::from_min_size(
                Pos2::new(container_left + pad, viewport.top() + pad),
                Vec2::new(SIDEBAR_WIDTH, sidebar_natural_height()),
            );
            // `overflow-hidden` on the animated wrapper clips the card (and its shadow).
            let clip = Rect::from_min_size(card.min, Vec2::new(sidebar_w, card.height()));
            let layer = egui::LayerId::new(Order::Background, Id::unique("desktop-sidebar"));
            ctx.set_sublayer(ui.layer_id(), layer);
            ui.scope_builder(UiBuilder::new().layer_id(layer).max_rect(clip), |ui| {
                ui.set_clip_rect(clip);
                if let Some(tool) =
                    sidebar(ui, card, self.route, &self.version, Id::unique("nav"), &pal)
                {
                    navigate_to = Some(tool);
                }
            });
        }

        // The mobile sidebar: an overlay that slides in over a dimmed backdrop.
        if self.mobile {
            let backdrop_t = tween(
                &ctx,
                Id::unique("mobile-backdrop"),
                if sidebar_open { 1.0 } else { 0.0 },
                0.3,
                CubicBezier::MOTION_EASE,
            );
            if backdrop_t > 0.0 {
                Area::new(Id::unique("mobile-backdrop-area"))
                    .order(Order::Middle)
                    .fixed_pos(viewport.min)
                    .movable(false)
                    .constrain(false)
                    .fade_in(false)
                    .show(&ctx, |ui| {
                        ui.painter()
                            .rect_filled(viewport, 0.0, backdrop_color(backdrop_t));
                        if sidebar_open
                            && ui
                                .interact(
                                    viewport,
                                    Id::unique("mobile-backdrop-hit"),
                                    Sense::click(),
                                )
                                .clicked()
                        {
                            self.store.state.sidebar_open = Some(false);
                            self.store.dirty = true;
                        }
                        ui.allocate_rect(viewport, Sense::hover());
                    });
                if sidebar_open {
                    blockers.push(viewport);
                }
            }
            let hidden_x = -1.1 * MOBILE_SIDEBAR_WIDTH;
            let x = spring(
                &ctx,
                Id::unique("mobile-sidebar-x"),
                if sidebar_open { 0.0 } else { hidden_x },
                None,
                &SIDEBAR_SPRING,
            );
            let rect = Rect::from_min_size(
                Pos2::new(viewport.left() + 16.0 + x, viewport.top() + 16.0),
                Vec2::new(MOBILE_SIDEBAR_WIDTH, viewport.height() - 32.0),
            );
            if rect.right() > viewport.left() {
                Area::new(Id::unique("mobile-sidebar"))
                    .order(Order::Middle)
                    .fixed_pos(rect.min)
                    .movable(false)
                    .constrain(false)
                    .fade_in(false)
                    .show(&ctx, |ui| {
                        let _ = ui.interact(rect, Id::unique("mobile-sidebar-bg"), Sense::click());
                        if let Some(tool) = sidebar(
                            ui,
                            rect,
                            self.route,
                            &self.version,
                            Id::unique("mobile-nav"),
                            &pal,
                        ) {
                            navigate_to = Some(tool);
                            // `onNavigate={close}`.
                            self.store.state.sidebar_open = Some(false);
                            self.store.dirty = true;
                        }
                        ui.allocate_rect(rect, Sense::hover());
                    });
            }
        }

        if toggle_sidebar {
            self.store.state.sidebar_open = Some(!sidebar_open);
            self.store.dirty = true;
        }
        if let Some(preference) = theme_choice {
            self.store.state.theme = preference;
            self.store.dirty = true;
        }
        if let Some(tool) = navigate_to {
            self.route = tool;
        }
        self.blockers = blockers;

        if self.wants_continuous_frames() {
            ctx.request_repaint();
        } else if let Some(deadline) = self.next_deadline(now) {
            let wait = ((deadline - now) / 1000.0).max(0.0);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_page(
    pages: &mut Pages,
    tool: Tool,
    ui: &mut Ui,
    origin: Pos2,
    width: f32,
    fill_height: f32,
    timing: PointerTiming,
    env: &mut Env<'_>,
) -> f32 {
    match tool {
        Tool::ReactionTimer => pages.reaction.show(ui, origin, width, fill_height, env),
        Tool::KeyboardTester => pages.keyboard.show(ui, origin, width, fill_height, env),
        Tool::ClickSpeed => pages.click.show(ui, origin, width, fill_height, env),
        Tool::PollingRate => pages
            .polling
            .show(ui, origin, width, fill_height, timing, env),
        Tool::RefreshRate => pages.refresh.show(ui, origin, width, fill_height, env),
    }
}

/// One-time egui settings.
fn configure_context(ctx: &egui::Context) {
    ctx.options_mut(|o| {
        // DOM clicks have no time or distance limit: press and release on the same
        // element is a click.
        o.input_options.max_click_duration = f64::INFINITY;
        o.input_options.max_click_dist = f32::INFINITY;
    });
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.2;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.animation_time = 0.0;
    });
}

/// egui's own widgets (only the scroll bars here) take colours from the visuals.
fn set_visuals(ctx: &egui::Context, pal: &Palette) {
    let dark = pal.theme == ResolvedTheme::Dark;
    let want = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    if ctx.theme() != want {
        ctx.set_theme(want);
    }
    let subtle = pal.ink_subtle;
    ctx.style_mut_of(want, |style| {
        let w = &mut style.visuals.widgets;
        w.inactive.bg_fill = subtle;
        w.inactive.fg_stroke.color = subtle;
        w.hovered.bg_fill = subtle;
        w.hovered.fg_stroke.color = subtle;
        w.active.bg_fill = subtle;
        w.active.fg_stroke.color = subtle;
        style.visuals.extreme_bg_color = Color32::TRANSPARENT;
        w.inactive.corner_radius = CornerRadius::same(3);
    });
}
