#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod about;
mod address;
mod analytics;
mod atlas;
mod border;
mod brand;
mod chart;
mod data;
mod dropdown;
mod explore;
mod failure;
mod files;
mod interface;
mod library;
mod locale;
mod units;
use locale::tr;
mod map;
mod motion;
mod notice;
mod palette;
#[cfg(feature = "proof")]
mod proof;
mod reveal;
mod storage;
mod streets;
mod theme;
mod updates;
mod window;
mod zoom;
use chart::{Chart, Mode};
use chrono::{Datelike, NaiveDate};
use data::{CITIES, Location, METRICS, Points, Query, Report, Selection, UNITS, mean};
use dropdown::Source;
use eframe::egui::*;
use failure::{Failure, Retry};
use motion::Motion;
use notice::Notice;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use theme::*;

fn main() -> eframe::Result {
    failure::startup();
    eframe::run_native(
        "UCE Atlas",
        eframe::NativeOptions {
            viewport: {
                let viewport = window::viewport();
                #[cfg(feature = "proof")]
                let viewport = if proof::dpi_mode() {
                    viewport
                        .with_clamp_size_to_monitor_size(false)
                        .with_inner_size([1920., 1080.])
                } else {
                    viewport
                };
                viewport
            },
            ..Default::default()
        },
        Box::new(|cc| {
            fonts(&cc.egui_ctx);
            let state = State::atlas_boot(&cc.egui_ctx);
            apply_fonts(&cc.egui_ctx);
            Ok(Box::new(Explorer {
                art: Art::new(&cc.egui_ctx),
                state,
            }))
        }),
    )
}
struct Explorer {
    art: Art,
    state: State,
}
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Page {
    Explore,
    Analyze,
    Trends,
    Saved,
    Settings,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Menu {
    City,
    Compare,
    Period,
    Mode,
    TrendCity,
    Metric,
    Years,
    Baseline,
    Aggregation,
    Season,
}
struct Pending {
    rx: Receiver<Result<Report, data::LoadError>>,
    trend: bool,
    query: Query,
}
struct State {
    atlas: atlas::Settings,
    page: Page,
    shown_page: Option<Page>,
    page_entered: f64,
    entered: f64,
    data_entered: f64,
    query: Selection,
    report: Option<Report>,
    chart: Chart,
    analyze_zoom: [zoom::Timeline; 2],
    pending: Option<Pending>,
    message: Option<Notice>,
    drafts: [about::feedback::Draft; 3],
    export_requested: bool,
    menu: Option<Menu>,
    picker: dropdown::Picker,
    camera: map::Camera,
    streets: streets::Streets,
    addresses: address::Addresses,
    city_search: String,
    compact: bool,
    location: bool,
    metric: usize,
    aggregation: usize,
    trends: analytics::Trends,
    library: library::Library,
    storage: storage::Storage,
    updates: updates::Updates,
}
impl State {
    fn new() -> Self {
        let mut chart = Chart::default();
        chart.mode = Mode::Monthly;
        Self {
            atlas: Default::default(),
            page: Page::Explore,
            shown_page: None,
            page_entered: -10.,
            entered: -10.,
            data_entered: -10.,
            query: Selection::default(),
            report: None,
            chart,
            analyze_zoom: Default::default(),
            pending: None,
            message: None,
            drafts: Default::default(),
            export_requested: false,
            menu: None,
            picker: Default::default(),
            camera: map::Camera::default(),
            streets: Default::default(),
            addresses: Default::default(),
            city_search: String::new(),
            compact: false,
            location: false,
            metric: 0,
            aggregation: 1,
            trends: analytics::Trends::new(),
            library: library::Library::load(),
            storage: storage::Storage::load(),
            updates: updates::Updates::load(),
        }
    }
    fn load(&mut self, ctx: &Context, trend: bool) {
        if self.pending.is_some() {
            return;
        }
        let Some(q) = (if trend {
            self.trends.query()
        } else {
            self.query.request()
        }) else {
            self.menu = Some(if trend { Menu::TrendCity } else { Menu::City });
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.pending = Some(Pending {
            rx,
            trend,
            query: q,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(q.load());
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        if self.message.is_some() {
            return;
        }
        let Some(task) = &self.pending else { return };
        let current = if task.trend {
            self.trends.query()
        } else {
            self.query.request()
        };
        if current != Some(task.query) {
            // Detach a superseded request immediately. Its reply belongs to its own channel.
            self.pending = None;
            return;
        }
        let result = match task.rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(_) => Err(data::LoadError(None, data::Problem::Interrupted)),
            Ok(result) => result,
        };
        let task = self.pending.take().unwrap();
        if result
            .as_ref()
            .is_ok_and(|r| r.cities.iter().any(|c| c.stale))
        {
            self.message = Some(Notice::Info(
                "NASA POWER could not refresh all data. Showing a saved copy for the same location and dates.",
            ));
        }
        match result {
            Err(e) => self.message = Some(Failure::load(e, task.trend)),
            Ok(r) if task.trend => {
                self.trends.set_report(r);
                self.trends.zoom = Default::default();
            }
            Ok(r) => {
                if let Some(place) = r.query.comparison
                    && r.cities[1].stats.is_none()
                {
                    self.message = Some(Failure::load(
                        data::LoadError(Some(place), data::Problem::Empty),
                        false,
                    ));
                }
                self.chart.reset(r.cities.len() == 2);
                self.analyze_zoom = Default::default();
                self.report = Some(r);
            }
        }
    }
    fn current(&self) -> Option<&Report> {
        self.report
            .as_ref()
            .filter(|r| Some(r.query) == self.query.request())
    }
    fn reset(&mut self) {
        self.query = Selection::default();
        self.trends = analytics::Trends::new();
        self.report = None;
        self.chart = Chart::default();
        self.analyze_zoom = Default::default();
        self.chart.mode = Mode::Monthly;
        self.atlas.restore_view = None;
        self.camera.reset(false);
        self.compact = false;
        self.metric = 0;
        self.aggregation = 1;
        self.location = false;
    }
    fn sidebar(&mut self, ui: &mut Ui, c: &Canvas) {
        c.glass(r(32., 32., 93., 440.));
        brand::logo(&c.p, r(47., 56., 64., 40.));
        let reset = hit(ui, r(44., 44., 69., 64.));
        hover_hint(ui, &reset, "Reset all");
        if reset.clicked() && self.pending.is_none() {
            let from = self.camera.uv;
            self.reset();
            self.camera.transition_from(ui.ctx(), from, false);
            self.page = Page::Explore;
        }
        for (i, (page, name)) in [
            (Page::Explore, "Explore · click again to toggle panels"),
            (Page::Analyze, "Analyze"),
            (Page::Trends, "Trends"),
            (Page::Saved, "Saved"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r(44., 132. + 88. * i as f32, 69., 64.);
            if c.button(
                ui,
                b,
                Some(i),
                "",
                if self.page == page {
                    Kind::Active
                } else {
                    Kind::Plain
                },
            ) {
                let compact = page == Page::Explore && self.page == page && !self.compact;
                if self.compact != compact && self.camera.uv.width() > 0.5 {
                    self.camera.fit(ui.ctx(), compact);
                }
                self.compact = compact;
                self.page = page;
                self.city_search.clear();
                self.addresses.clear();
                self.menu = None;
            }
            if ui.rect_contains_pointer(b) {
                egui_tooltip(ui, name);
            }
        }
    }
}
fn egui_tooltip(ui: &Ui, msg: &str) {
    if interface::options().tooltips {
        data_tip(ui, msg);
    }
}

fn data_tip(ui: &Ui, msg: &str) {
    if ui.is_enabled()
        && let Some(point) = ui.ctx().pointer_hover_pos()
    {
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::new("pointer-tip-request"), (tr(msg).to_owned(), point))
        });
    }
}

fn hover_hint(ui: &Ui, response: &Response, msg: &str) {
    if interface::options().tooltips && response.hovered() && !response.is_pointer_button_down_on()
    {
        let delay = 0.32;
        let elapsed = ui.input(|i| i.pointer.time_since_last_movement());
        if elapsed >= delay {
            egui_tooltip(ui, msg);
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f32(delay - elapsed));
        }
    }
}

fn paint_tooltip(ctx: &Context, blocked: bool) {
    let request = ctx.data_mut(|d| d.remove_temp::<(String, Pos2)>(Id::new("pointer-tip-request")));
    let Some(((msg, point), alpha)) = motion::popup(
        ctx,
        Id::new("pointer-tip"),
        request.filter(|_| !blocked),
        0.13,
        0.12,
    ) else {
        return;
    };
    let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("pointer-tip")));
    p.set_opacity(alpha);
    let t = tone();
    let bounds = ctx.screen_rect().shrink(8.);
    let text = ctx.fonts(|f| f.layout(msg, font(13.), t.ink, 340.));
    let size = text.size() + vec2(22., 14.);
    let x = (point.x + 12.).clamp(bounds.left(), (bounds.right() - size.x).max(bounds.left()));
    let y = if point.y + 22. + size.y > bounds.bottom() {
        point.y - size.y - 12.
    } else {
        point.y + 22.
    };
    let b = Rect::from_min_size(pos2(x, y + interface::travel(3.) * (1. - alpha)), size);
    p.rect(b, 7, t.paper, (1., t.edge), StrokeKind::Inside);
    p.galley(b.min + vec2(11., 7.), text, t.ink);
}
impl eframe::App for Explorer {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let mut prefs = self
            .state
            .atlas
            .pending_locale
            .unwrap_or_else(locale::prefs);
        if prefs.map.remember {
            prefs.map.position = self
                .state
                .atlas
                .restore_view
                .or_else(|| self.state.camera.bookmark(self.state.compact));
        } else {
            prefs.map.position = None;
        }
        if prefs != locale::prefs()
            && let Err(error) = locale::save(prefs)
        {
            failure::log("map preferences", error.kind());
        }
    }
    #[cfg(feature = "proof")]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if proof::latency_mode() {
            proof::inject_click(ctx, input);
            return;
        }
        if std::env::args().any(|arg| arg == "--switch-proof") {
            input.system_theme = Some(Theme::Dark);
            return;
        }
        if proof::dpi_mode() {
            proof::scale_input(ctx, input);
            return;
        }
        // Exercise the hover path over March in the bundled 1440x900 demo.
        if self.state.page == Page::Explore && self.state.current().is_some() {
            input
                .events
                .push(Event::PointerMoved(pos2(1182., 392.) + window::offset(ctx)));
        }
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        window::native_corners(ctx, _frame);
        #[cfg(feature = "proof")]
        self.proof(ctx);
        self.frame(ctx);
        #[cfg(windows)]
        brand::taskbar::update(ctx, _frame);
        #[cfg(feature = "proof")]
        if proof::latency_mode() {
            proof::sample_switch(ctx);
        }
        self.state.storage_dialog(ctx, _frame);
        #[cfg(windows)]
        if let Some(Notice::Feedback(form)) = &mut self.state.message {
            form.pick_screenshot(ctx, _frame);
        }
        // Run the native owner-modal dialog outside the dashboard's UI pass.
        if std::mem::take(&mut self.state.export_requested) {
            let dir = self.state.storage.folder();
            self.state
                .export(|name| files::choose_csv(_frame, name, &dir));
            ctx.request_repaint();
        }
    }
}
impl Explorer {
    fn frame(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
        }
        let a = &mut self.state;
        if let Some(p) = a.atlas.pending_locale.take() {
            let previous_language = locale::uk();
            if let Err(e) = locale::save(p) {
                a.message = Some(Failure::write("Could not save settings", &e, None));
            }
            if locale::uk() != previous_language {
                a.entered = ctx.input(|i| i.time);
            }
        }
        apply_fonts(ctx);
        a.storage_update(ctx);
        a.updates.tick(ctx);
        a.atlas_update(ctx, &mut self.art);
        let loading = a.pending.as_ref().map(|task| task.trend);
        a.poll();
        if a.page != Page::Settings
            && a.menu.is_none()
            && a.message.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F))
        {
            a.menu = Some(if a.page == Page::Trends {
                Menu::TrendCity
            } else {
                Menu::City
            });
        }
        a.addresses.poll(
            ctx,
            a.query,
            if a.page == Page::Trends {
                a.trends.city
            } else {
                None
            },
        );
        let now = ctx.input(|i| i.time);
        if let Some(trend) = loading
            && a.pending.is_none()
            && a.message.is_none()
            && (if trend {
                a.page == Page::Trends
            } else {
                matches!(a.page, Page::Explore | Page::Analyze)
            })
        {
            a.data_entered = now;
        }
        let offset = window::offset(ctx);
        let size = ctx.screen_rect().size() - offset;
        let workspace_page = a.page;
        let (bounds, shift) = interface::layout(ctx, a, size, offset);
        // Keep the map, page layouts and their hit targets in content coordinates.
        ctx.set_transform_layer(
            LayerId::background(),
            emath::TSTransform::from_translation(offset - shift),
        );
        let scale = (size.x / 1440.).min(size.y / 900.) * interface::options().factor();
        if scale > 0. && (scale - 1.).abs() > 0.002 {
            ctx.set_zoom_factor(ctx.zoom_factor() * scale);
        }
        CentralPanel::default()
            .frame(Frame::new().fill(tone().surface))
            .show(ctx, |ui| {
                let mut board = ui.new_child(UiBuilder::new().max_rect(bounds));
                let ui = &mut board;
                ui.set_clip_rect(bounds);
                ui.painter().rect_filled(bounds, 0, tone().surface);
                a.picker.begin();
                // Modal owns input blocking. Disabling the entire UI here would
                // instantly grey the page before the animated backdrop appears.
                let uv = if a.page == Page::Explore {
                    Some(a.map(ui, &mut self.art))
                } else {
                    a.streets.pause();
                    None
                };
                let c = Canvas {
                    street_blur: a.streets.glass(uv),
                    p: ui.painter().clone(),
                    art: &self.art,
                    uv,
                };
                if a.atlas.enabled {
                    a.atlas_rail(ui, &c)
                } else {
                    a.sidebar(ui, &c);
                }
                if workspace_page != a.page && interface::options().factor() > 1. {
                    ctx.request_discard("Reset enlarged workspace");
                    return;
                }
                if Some(a.page) != a.shown_page {
                    a.shown_page = Some(a.page);
                    a.page_entered = now;
                    a.entered = now;
                    a.data_entered = now - 10.;
                }
                if a.atlas.enabled {
                    a.atlas_page(ui, &c);
                } else {
                    match a.page {
                        Page::Explore => a.explore(ui, &c),
                        Page::Analyze => a.analyze(ui, &c),
                        Page::Trends => a.trends(ui, &c),
                        Page::Saved => a.saved(ui, &c),
                        Page::Settings => a.atlas_page(ui, &c),
                    }
                }
                a.dropdown(ctx, &c);
                let busy = a.pending.is_some();
                if let Some((_, strength)) =
                    motion::popup(ctx, Id::new("busy"), busy.then_some(()), 0.17, 0.16)
                {
                    let anchor = if a.page == Page::Explore {
                        pos2(size.x * 0.5, 54.)
                    } else {
                        pos2(size.x * 0.5, size.y - 48.)
                    };
                    loading_indicator(ctx, anchor + offset, now as f32, strength);
                }
                if Some(a.page) != a.shown_page {
                    ctx.request_repaint();
                }
            });
        self.art.finish_map_frame(ctx);
        if workspace_page == a.page {
            interface::scroll(ctx, a, bounds.size() - size, shift);
        }
        a.update_toast(ctx, &self.art);
        paint_tooltip(ctx, a.message.is_some() || a.menu.is_some());
        if let Some(message) = &mut a.message
            && message.show(ctx, &self.art, files::open_folder)
        {
            match a.message.take() {
                Some(Notice::Feedback(f)) => f.keep(&mut a.drafts),
                Some(Notice::Confirm {
                    accepted: true,
                    operation,
                    ..
                }) => a.storage_confirm(ctx, operation),
                Some(Notice::Error(f)) if f.accepted => match f.retry {
                    Some(Retry::Load(trend)) => a.load(ctx, trend),
                    Some(Retry::Export) => a.export_requested = true,
                    Some(Retry::Save(location)) => a.save(location),
                    None => (),
                },
                _ => (),
            }
        }
        window::show(ctx, offset);
        a.atlas.paint_transition(ctx);
        if interface::grabbing(ctx) {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_and_reset_have_no_selection_or_measurements() {
        let mut state = State::new();
        let ctx = Context::default();
        for _ in 0..2 {
            assert_eq!(state.query.primary, None);
            assert_eq!(state.query.comparison, None);
            assert!(state.query.request().is_none());
            assert!(!state.location && state.report.is_none());
            assert!(state.trends.city.is_none() && state.trends.current().is_none());
            assert!(state.trends.query().is_none());
            for trend in [false, true] {
                state.load(&ctx, trend);
                assert!(state.pending.is_none());
                assert!(state.menu == Some(if trend { Menu::TrendCity } else { Menu::City }));
                state.menu = None;
            }
            state.save(true);
            assert!(state.message.take().is_some());
            state.select_city(Location::City(1));
            assert!(state.query.comparison.is_none());
            assert!(state.current().is_none() && state.trends.current().is_none());
            state.query.comparison = Some(Location::City(0));
            state.report = Some(data::example());
            state.trends.set_report(data::archived_trend());
            assert!(state.current().is_some() && state.trends.current().is_some());
            state.select_city(Location::City(2));
            assert!(state.current().is_none() && state.trends.current().is_none());
            state.reset();
        }
    }
    #[test]
    fn fullscreen_toggle_preserves_query() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        let q = app.state.query;
        for fullscreen in [false, true] {
            let mut input = RawInput {
                screen_rect: Some(r(0., 0., 1919., 1056.)),
                events: vec![Event::Key {
                    key: Key::F11,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .fullscreen = Some(fullscreen);
            let out = ctx.run(input, |ctx| app.frame(ctx));
            assert!(out.viewport_output[&ViewportId::ROOT].commands.iter().any(
                |cmd| matches!(cmd, ViewportCommand::Fullscreen(next) if *next != fullscreen)
            ));
            assert_eq!(app.state.query, q);
        }
    }
    #[test]
    fn analyze_plots_zoom_at_cursor_pan_and_reset_independently() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        app.state.page = Page::Analyze;
        let report = data::example();
        app.state.query = report.query.into();
        app.state.report = Some(report);
        let mut frame = |time, events| {
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(0., 0., 1440., 900.)),
                ..Default::default()
            };
            let _ = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            app.state.analyze_zoom.map(|z| z.view)
        };
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 120.),
            modifiers: Modifiers::NONE,
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let full = zoom::Axis::default();
        let line = pos2(603. + 771. * 0.22, 350.);
        let rain = pos2(601. + 346. * 0.78, 720.);
        frame(0., vec![]);
        frame(2., vec![Event::PointerMoved(line)]);
        assert_eq!(frame(2.1, vec![wheel.clone()]), [full, full]);
        let mid = frame(2.2, vec![])[0];
        let [closer, other] = frame(2.5, vec![]);
        assert_eq!(other, full);
        assert!(1. > mid.span && mid.span > closer.span);
        for axis in [mid, closer] {
            assert!((axis.left + axis.span * 0.22 - 0.22).abs() < 0.0001);
        }
        frame(2.6, vec![Event::PointerMoved(rain)]);
        frame(2.7, vec![wheel]);
        let [stable, bars] = frame(3.1, vec![]);
        assert_eq!(stable, closer);
        assert!(bars.span < 1. && (bars.left + bars.span * 0.78 - 0.78).abs() < 0.0001);
        let moved = rain + vec2(60., 0.);
        frame(3.2, vec![press(rain, true)]);
        frame(3.3, vec![Event::PointerMoved(moved)]);
        let [same, shifted] = frame(3.4, vec![press(moved, false)]);
        assert_eq!(same, closer);
        assert!(shifted.left < bars.left && shifted.span == bars.span);
        let plus = pos2(1249., 544.);
        frame(3.5, vec![Event::PointerMoved(plus)]);
        frame(3.55, vec![press(plus, true)]);
        frame(3.60, vec![press(plus, false)]);
        assert!(frame(4.1, vec![])[0].span < closer.span);
        let reset = pos2(889., 835.);
        frame(4.2, vec![Event::PointerMoved(reset)]);
        frame(4.25, vec![press(reset, true)]);
        frame(4.30, vec![press(reset, false)]);
        let [line_view, reset_bars] = frame(4.9, vec![]);
        assert_eq!(reset_bars, full);
        assert!(line_view.span < closer.span);
        frame(5., vec![Event::PointerMoved(line)]);
        for t in [5.1, 5.2] {
            frame(t, vec![press(line, true)]);
            frame(t + 0.04, vec![press(line, false)]);
        }
        assert_eq!(frame(6., vec![]), [full, full]);
    }
    #[test]
    fn trends_wheel_pan_buttons_and_reset() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        app.state.page = Page::Trends;
        let report = data::archived_trend();
        app.state.trends.city = Some(report.query.primary);
        app.state.trends.set_report(report);
        let mut frame = |time, events| {
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(0., 0., 1440., 900.)),
                ..Default::default()
            };
            let _ = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            app.state.trends.zoom.view
        };
        let wheel = |dy| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., dy),
            modifiers: Modifiers::NONE,
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let cursor = |anchor, y| pos2(202. + 855. * anchor, y);
        let anchor = 0.22;
        let point = cursor(anchor, 400.);
        frame(0., vec![]);
        frame(3., vec![Event::PointerMoved(point)]);
        let start = frame(3.1, vec![wheel(120.)]);
        let during = frame(3.2, vec![]);
        let end = frame(3.5, vec![]);
        assert!(start.span > during.span && during.span > end.span);
        for axis in [during, end] {
            assert!((axis.left + anchor * axis.span - anchor).abs() < 0.0001);
        }
        let bars = cursor(0.8, 760.);
        frame(3.6, vec![Event::PointerMoved(bars)]);
        frame(3.7, vec![wheel(120.)]);
        let closer = frame(4.1, vec![]);
        assert!(closer.span < end.span);
        assert!((closer.left + closer.span * 0.8 - end.left - end.span * 0.8).abs() < 0.0001);
        let moved = bars - vec2(110., 0.);
        frame(4.2, vec![press(bars, true)]);
        frame(4.25, vec![Event::PointerMoved(moved)]);
        let after = frame(4.3, vec![press(moved, false)]);
        assert!(after.left > closer.left && after.span == closer.span);
        let plus = pos2(875., 290.);
        frame(4.5, vec![Event::PointerMoved(plus)]);
        frame(4.6, vec![press(plus, true)]);
        frame(4.65, vec![press(plus, false)]);
        let centered = frame(5.2, vec![]);
        assert!(centered.span < after.span);
        assert!(
            (centered.left + centered.span * 0.5 - after.left - after.span * 0.5).abs() < 0.0001
        );
        frame(5.3, vec![Event::PointerMoved(point)]);
        for i in 0..2 {
            frame(5.4 + i as f64 * 0.1, vec![press(point, true)]);
            frame(5.45 + i as f64 * 0.1, vec![press(point, false)]);
        }
        assert!((centered.span..1.).contains(&frame(5.76, vec![]).span));
        assert_eq!(frame(6.4, vec![]), zoom::Axis::default());
    }
    #[test]
    fn navigation_and_pickers_at_three_window_sizes() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1919., 1056.)] {
            let frame = |app: &mut Explorer, events: Vec<Event>| {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size / ctx.zoom_factor())),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            };
            for _ in 0..4 {
                frame(&mut app, vec![]);
            }
            let pointer_click = |app: &mut Explorer, x, y, button| {
                let pos = pos2(x, y);
                frame(app, vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    frame(
                        app,
                        vec![Event::PointerButton {
                            pos,
                            button,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                }
                frame(app, vec![]);
            };
            let click = |app: &mut Explorer, x, y| pointer_click(app, x, y, PointerButton::Primary);
            click(&mut app, 74., 252.);
            assert!(app.state.page == Page::Analyze);
            click(&mut app, 332., 420.);
            assert_eq!(app.state.metric, 1);
            click(&mut app, 78., 340.);
            assert!(app.state.page == Page::Trends);
            click(&mut app, 79., 428.);
            assert!(app.state.page == Page::Saved);
            click(&mut app, 79., 164.);
            assert!(app.state.page == Page::Explore);
            // Independent on-screen locations in the 1440 × 900 reference frame.
            let ratio = (size / ctx.zoom_factor() / vec2(1440., 900.)).max_elem();
            let dx = (size.x / ctx.zoom_factor() - 1440.).max(0.);
            let top = app.state.camera.uv.min.y * 900.;
            click(&mut app, 786.3 * ratio, (226.1 - top) * ratio);
            assert_eq!(app.state.query.primary, Some(Location::City(3)));
            click(&mut app, 1387. + dx, 52.);
            assert!((0.8..1.).contains(&app.state.camera.uv.width()));
            for _ in 0..32 {
                frame(&mut app, vec![]);
            }
            assert!((app.state.camera.uv.width() - 1. / 1.8).abs() < 0.001);
            let poltava = map::screen_point(app.state.camera.uv, map::city_uv(15));
            click(&mut app, poltava.x * ratio, poltava.y * ratio);
            assert_eq!(app.state.query.primary, Some(Location::City(15)));
            click(&mut app, 990. + dx, 55.);
            assert!(app.state.camera.uv.width() < 1.);
            for _ in 0..32 {
                frame(&mut app, vec![]);
            }
            assert_eq!(app.state.camera.uv, app.state.camera.overview(false));

            let offset = (size / ctx.zoom_factor() - vec2(1440., 900.)) * 0.5;
            let cursor = pos2(570., 250.) + offset;
            frame(&mut app, vec![Event::PointerMoved(cursor)]);
            frame(
                &mut app,
                vec![Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., 35.),
                    modifiers: Modifiers::NONE,
                }],
            );
            frame(&mut app, vec![]);
            assert!(app.state.camera.uv.width() < 1.);
            for _ in 0..30 {
                frame(&mut app, vec![]);
            }
            let before = app.state.camera.uv;
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&mut app, vec![button(cursor, true)]);
            let moved = cursor + vec2(-20., -10.);
            frame(&mut app, vec![Event::PointerMoved(moved)]);
            frame(&mut app, vec![button(moved, false)]);
            assert!(app.state.camera.uv.min.x > before.min.x);
            assert_eq!(app.state.query.primary, Some(Location::City(15)));
            click(&mut app, 76., 164.);
            assert!(app.state.compact);
            click(&mut app, 76., 164.);
            assert!(!app.state.compact);
            for _ in 0..32 {
                frame(&mut app, vec![]);
            }
            let original = app.state.query;
            // Project a known location in Poland rather than relying on a fixed
            // pixel, which can fall inside Ukraine on a wider monitor.
            let lublin = map::screen_point(
                app.state.camera.uv,
                map::location_uv(Location::point(51.246, 22.568)),
            ) * ratio;
            click(&mut app, lublin.x, lublin.y);
            assert_eq!(app.state.query, original);
            assert!(app.state.addresses.outside_until > 0.);
            pointer_click(&mut app, lublin.x, lublin.y, PointerButton::Secondary);
            assert_eq!(app.state.query, original);
            click(&mut app, 695., 375.);
            let first = app.state.query.primary;
            assert!(first.is_some_and(Location::custom), "{first:?}");
            assert_eq!(app.state.trends.city, first);
            pointer_click(&mut app, 720., 220., PointerButton::Secondary);
            assert!(app.state.query.comparison.is_some_and(Location::custom));
            assert_eq!(app.state.query.primary, first);
            assert!(app.state.current().is_none());
            click(&mut app, 471., 55.);
            assert!(app.state.menu == Some(Menu::City));
            app.state.menu = None;
            click(&mut app, 1104. + dx, 230.);
            assert!(app.state.menu == Some(Menu::City));
            app.state.menu = None;
            app.state.query.comparison = None;
            for id in 0..CITIES.len() {
                app.state.select_city(Location::City(id));
                assert_eq!(app.state.query.primary, Some(Location::City(id)));
                assert_ne!(Some(Location::City(id)), app.state.query.comparison);
                frame(&mut app, vec![]);
            }
        }
    }
}
