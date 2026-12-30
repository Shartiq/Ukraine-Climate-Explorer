//! Atlas layout. All pages share the original report, geography and persistence.
use super::*;

#[path = "appearance.rs"]
pub(super) mod appearance;

pub const RAIL: f32 = 96.;
pub const SIDE: f32 = 367.;
pub const FOOT: f32 = 32.;
pub const HEAD: f32 = 146.;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SettingsTab {
    #[default]
    Appearance,
    Language,
    Units,
    Map,
    Interface,
    Storage,
    Feedback,
    About,
}
#[derive(Default)]
pub struct Settings {
    pub enabled: bool,
    pub(super) theme_scroll: f32,
    follow_card: Option<usize>,
    monthly: Option<(Query, zoom::Timeline)>,
    pub(super) next: Option<usize>,
    pub(super) reveal: reveal::Reveal,
    pub(super) tab: SettingsTab,
    pub(super) pending_locale: Option<locale::Preferences>,
    pub(super) previous: Option<Page>,
    pub(super) preview: Option<map::Camera>,
    pub(super) restore_view: Option<[f32; 3]>,
    pub(super) follow_system: bool,
    switch: Option<appearance::ThemeSwitch>,
    change_mode: bool,
}
impl Settings {
    pub(super) fn paint_transition(&mut self, ctx: &Context) {
        self.reveal.paint(ctx);
        // The capture and reveal must never include the moving thumb.
        if let Some(switch) = self.switch.take() {
            switch.paint(&reveal::painter(ctx), interface::origin(ctx));
        }
    }

    pub(super) fn toggle_system(&mut self) {
        self.follow_system = !self.follow_system;
        self.change_mode = true;
    }
}
pub fn map_rect(view: Rect, compact: bool) -> Rect {
    r(
        RAIL,
        0.,
        view.width() - RAIL - if compact { 0. } else { SIDE },
        view.height() - FOOT,
    )
}
pub fn map_guards(view: Rect, compact: bool) -> Vec<Rect> {
    let m = map_rect(view, compact);
    vec![
        r(0., 0., RAIL, view.height()),
        r(m.right(), 0., SIDE, view.height()),
        r(0., m.bottom(), view.width(), FOOT),
        r(120., 20., 330., 54.),
        r(m.right() - 138., 20., 118., 54.),
        r(m.right() - 80., 78., 62., 100.),
        r(118., m.bottom() - 94., 285., 65.),
    ]
}
// The native window needs its icon before egui receives the first theme event.
#[cfg(windows)]
fn desktop_theme() -> Option<Theme> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let mut light = 0u32;
    let mut size = std::mem::size_of_val(&light) as u32;
    // SAFETY: the buffer is a writable DWORD and both strings are nul-terminated.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut light).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(if light == 0 {
        Theme::Dark
    } else {
        Theme::Light
    })
}

pub(super) fn startup_palette(ctx: Option<&Context>) -> (usize, bool) {
    let saved = std::fs::read_to_string(palette_path()).unwrap_or_default();
    if matches!(saved.trim(), "" | "System") && !cfg!(any(test, feature = "proof")) {
        (system_palette(ctx), true)
    } else {
        (
            THEMES
                .iter()
                .position(|t| t.name == saved.trim())
                .unwrap_or(2),
            false,
        )
    }
}

fn system_palette(ctx: Option<&Context>) -> usize {
    let theme = ctx.and_then(Context::system_theme);
    #[cfg(windows)]
    let theme = theme.or_else(desktop_theme);
    if theme == Some(Theme::Light) { 0 } else { NOIR }
}
fn palette_path() -> std::path::PathBuf {
    library::dir().join("palette.txt")
}
pub fn tab(ui: &mut Ui, c: &Canvas, b: Rect, icon: Option<usize>, label: &str, on: bool) -> bool {
    tab_with_icon(
        ui,
        c,
        b,
        icon.map(|i| move |pt, col| c.icon(i, pt, 17., col)),
        label,
        on,
    )
}

fn tab_with_icon(
    ui: &mut Ui,
    c: &Canvas,
    b: Rect,
    icon: Option<impl FnOnce(Pos2, Color32)>,
    label: &str,
    on: bool,
) -> bool {
    let res = hit(ui, b);
    let h = ui.ctx().animate_bool_with_time(
        res.id.with("underline"),
        on,
        crate::interface::duration(0.18),
    );
    let t = tone();
    let hover = ui.ctx().animate_bool_with_time(
        res.id.with("tab-hover"),
        res.hovered() || res.has_focus(),
        interface::duration(0.14),
    );
    let col = t.mute.lerp_to_gamma(t.ink, hover).lerp_to_gamma(t.tab, h);
    let highlight = b.shrink2(vec2(0., 8.)).expand2(vec2(5., 0.));
    if hover > 0. {
        c.p.rect_filled(highlight, 7, t.tab.gamma_multiply(0.075 * hover));
    }
    if res.has_focus() {
        c.p.rect_stroke(highlight, 7, (1., t.tab), StrokeKind::Inside);
    }
    let has_icon = icon.is_some();
    if let Some(draw) = icon {
        draw(b.left_center() + vec2(8., 0.), col);
    }
    text(
        &c.p,
        b.left() + if has_icon { 25. } else { 0. },
        b.center().y,
        label,
        14.,
        col,
    );
    if h > 0. {
        c.p.hline(
            b.left()..=b.left() + h * b.width(),
            b.bottom() - 1.,
            (2.5, tone().tab),
        );
    }
    res.clicked()
}
pub fn end(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, col: Color32) {
    p.text(
        pos2(x, y),
        Align2::RIGHT_CENTER,
        tr(&s.to_string()),
        font(size),
        col,
    );
}
pub fn summary(p: &Painter, x: f32, y: f32, v: &str, u: &str, size: f32, col: Color32) {
    let b = p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        locale::number(v.into()),
        font(size),
        col,
    );
    text(p, b.right() + 6., y + size * 0.18, u, 16., tone().mute);
}
pub fn date_range(q: Selection) -> String {
    format!("{} – {}", locale::date(q.start), locale::date(q.end))
}
impl State {
    pub fn atlas_boot(ctx: &Context) -> Self {
        locale::boot();
        let mut state = Self::new();
        let (i, follow_system) = startup_palette(Some(ctx));
        state.atlas.follow_system = follow_system;
        activate(i, ctx);
        state.atlas.enabled = true;
        state.camera.atlas = true;
        state.camera.reset(false);
        state.atlas.restore_view = locale::prefs().map.position;
        state.metric = 1;
        state.aggregation = 0;
        state.trends.years = [2006, 2025];
        let mut settings = None;
        for arg in std::env::args_os().skip(1) {
            settings = Some(match arg.to_str() {
                Some("--demo") => {
                    state.demo();
                    continue;
                }
                Some("--appearance-settings") => SettingsTab::Appearance,
                Some("--language-settings") => SettingsTab::Language,
                Some("--units-settings") => SettingsTab::Units,
                Some("--map-settings") => SettingsTab::Map,
                Some("--interface-settings") => SettingsTab::Interface,
                Some("--storage-settings") => SettingsTab::Storage,
                Some("--about-settings") => SettingsTab::About,
                Some("--feedback-settings") => SettingsTab::Feedback,
                _ => continue,
            });
        }
        if let Some(tab) = settings {
            state.atlas.previous = Some(state.page);
            state.page = Page::Settings;
            state.atlas.tab = tab;
        }
        state
    }
    pub(super) fn demo(&mut self) {
        self.query = Selection {
            primary: Some(Location::City(0)),
            comparison: Some(Location::City(1)),
            ..Default::default()
        };
        self.report = Some(self.query.request().unwrap().load().unwrap());
        self.trends = analytics::Trends::new();
        self.trends.city = Some(Location::City(1));
        self.trends.years = [2006, 2025];
        self.trends.set_report(data::archived_trend());
        self.chart.reset(true);
        self.analyze_zoom = Default::default();
        self.metric = 1;
        self.aggregation = 0;
        self.compact = false;
        self.atlas.restore_view = None;
        self.camera.reset(false);
        self.location = true;
        self.page = Page::Analyze;
        self.menu = None;
    }
    pub fn atlas_update(&mut self, ctx: &Context, art: &mut Art) {
        if self.message.is_some() {
            return;
        }
        if self.atlas.enabled
            && self.menu.is_none()
            && self.page == Page::Settings
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.page = self.atlas.previous.take().unwrap_or(Page::Explore);
        }
        if self.atlas.enabled && ctx.input(|i| i.key_pressed(Key::F6)) {
            self.atlas.next = Some(next_theme(self.atlas.reveal.target()));
            self.atlas.follow_card = self.atlas.next;
        }
        let manual = self
            .atlas
            .next
            .take()
            .or_else(|| (self.atlas.change_mode && !self.atlas.follow_system).then(palette));
        if manual.is_some() {
            self.atlas.follow_system = false;
        }
        if (std::mem::take(&mut self.atlas.change_mode) || manual.is_some())
            && self.atlas.enabled
            && !cfg!(any(test, feature = "proof"))
        {
            let preference = if self.atlas.follow_system {
                "System"
            } else {
                THEMES[manual.unwrap_or_else(palette)].name
            };
            if let Err(e) = std::fs::create_dir_all(library::dir())
                .and_then(|_| storage::atomic(&palette_path(), preference.as_bytes()))
            {
                self.message = Some(Failure::write("Could not save theme", &e, None));
            }
        }
        let next = if self.atlas.follow_system {
            let index = system_palette(Some(ctx));
            (index != self.atlas.reveal.target()).then_some(index)
        } else {
            manual
        };
        let origin = if self.page == Page::Settings
            && self.atlas.follow_system
            && self.atlas.tab == SettingsTab::Appearance
        {
            let offset = window::offset(ctx);
            Some(
                appearance::switch_center(
                    (ctx.screen_rect().size() - offset).max(vec2(1440., 900.)),
                ) + interface::origin(ctx),
            )
        } else if self.page == Page::Settings {
            let size = (ctx.screen_rect().size() - window::offset(ctx)).max(vec2(1440., 900.));
            let card =
                appearance::card_rect(size, next.unwrap_or_else(|| self.atlas.reveal.target()))
                    .translate(vec2(0., -self.atlas.theme_scroll));
            let view = r(0., HEAD, size.x, size.y - HEAD - FOOT);
            let center = if view.intersects(card) {
                view.intersect(card).center()
            } else {
                view.center()
            };
            Some(center + interface::origin(ctx))
        } else {
            None
        };
        if let Some(i) = self.atlas.reveal.update(ctx, next, origin) {
            activate(i, ctx);
            if art.theme_id != i {
                // Decoded street tiles contain the palette active when the worker started.
                self.streets.pause();
                self.streets = Default::default();
                art.recolor();
            }
            ctx.request_repaint();
        }
    }
    pub fn atlas_rail(&mut self, ui: &mut Ui, c: &Canvas) {
        let (w, h) = (ui.max_rect().width(), ui.max_rect().height());
        let t = tone();
        let p = &c.p;
        p.rect_filled(r(0., 0., 96., h), 0, t.paper.lerp_to_gamma(t.map, 0.10));
        p.vline(95.5, 0. ..=h, (1., t.edge.gamma_multiply(0.42)));
        brand::logo(p, r(16., 28., 64., 40.));
        let reset = hit(ui, r(10., 15., 76., 66.));
        hover_hint(ui, &reset, "Clear selection");
        if reset.clicked() && self.pending.is_none() {
            self.reset();
            self.metric = 1;
            self.aggregation = 0;
            self.trends.years = [2006, 2025];
            self.page = Page::Explore;
            self.menu = None;
        }
        for (i, (name, page)) in [
            ("Explore", Page::Explore),
            ("Compare", Page::Analyze),
            ("Trends", Page::Trends),
            ("Saved", Page::Saved),
            ("Settings", Page::Settings),
        ]
        .into_iter()
        .enumerate()
        {
            let y = if page == Page::Settings {
                h - 100.
            } else {
                117. + (88. + interface::density() * 6.) * i as f32
            };
            let b = r(0., y, 95., 82. + interface::density() * 6.);
            let res = hit(ui, b);
            let on = self.page == page;
            let ink = if on {
                t.tab
            } else if res.hovered() {
                tone().ink
            } else {
                tone().mute
            };
            let a = ui.ctx().animate_bool_with_time(
                res.id.with(i),
                on,
                crate::interface::duration(0.22),
            );
            if a > 0. {
                p.rect_filled(b, 0, t.tab.gamma_multiply(a * 0.085));
                p.rect_filled(r(0., b.top() + 11., 3., 60.), 1, t.tab.gamma_multiply(a));
            }
            let pt = b.center() - vec2(0., 11.);
            if page == Page::Settings {
                appearance::gear(p, pt, ink);
                if self.updates.available() {
                    p.circle(pt + vec2(12., -10.), 4., t.tab, (1., t.paper));
                }
            } else {
                c.icon(i, pt, 24., ink);
            }
            center(
                p,
                b.center() + vec2(0., 18.),
                name,
                if locale::uk() && page == Page::Settings {
                    11.
                } else {
                    12.5
                },
                ink,
            );
            if res.clicked() {
                if page == Page::Settings && !on {
                    self.atlas.previous = Some(self.page);
                }
                let compact = page == Page::Explore && on && !self.compact;
                if compact != self.compact {
                    if let Some(view) = self.camera.bookmark(self.compact) {
                        self.camera.restore(view, compact);
                    } else {
                        self.camera.fit(ui.ctx(), compact);
                    }
                }
                self.compact = compact;
                self.page = page;
                self.city_search.clear();
                self.addresses.clear();
                self.menu = None;
            }
        }
        let b = r(96., h - FOOT, w - 96., FOOT);
        p.rect_filled(b, 0, t.paper);
        line(p, 96., b.top(), w - 96.);
        if self.page == Page::Explore {
            text(
                p,
                116.,
                h - 16.,
                "© OpenStreetMap contributors    ·    geoBoundaries    ·    Natural Earth    ·    GeoNames",
                11.5,
                tone().mute,
            );
            if hit(ui, r(110., h - 30., 200., 27.)).clicked() {
                ui.ctx()
                    .open_url(OpenUrl::new_tab("https://www.openstreetmap.org/copyright"));
            }
            end(
                p,
                w - 20.,
                h - 16.,
                "Click to select    ·    Shift + click for exact point    ·    Right-click to compare",
                11.5,
                tone().mute,
            );
        } else {
            text(
                p,
                116.,
                h - 16.,
                if self.page == Page::Settings {
                    "Changes are saved on this device"
                } else if self.page == Page::Saved {
                    "Stored on this device"
                } else {
                    "NASA POWER    ·    Daily data"
                },
                11.5,
                tone().mute,
            );
            if self.page == Page::Settings {
                end(p, w - 20., h - 16., "Esc to return", 11.5, t.mute);
            } else if self.page != Page::Saved {
                end(
                    p,
                    w - 20.,
                    h - 16.,
                    "Scroll to zoom    ·    Drag to pan    ·    Double-click to reset",
                    11.5,
                    tone().mute,
                );
            }
        }
    }
    pub fn atlas_page(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let t = tone();
        let (w, h) = (ui.max_rect().width(), ui.max_rect().height());
        if self.page != Page::Explore {
            p.rect_filled(r(96., 0., w - 96., HEAD), 0, t.surface);
            line(p, 96., HEAD - 0.5, w - 96.);
        }
        if !matches!(self.page, Page::Saved | Page::Settings)
            && !(self.page == Page::Explore && self.compact)
        {
            let y = if self.page == Page::Explore { 0. } else { HEAD };
            let b = r(w - SIDE, y, SIDE, h - y - FOOT);
            p.rect_filled(b, 0, t.paper.lerp_to_gamma(t.surface, 0.35));
            p.vline(b.left(), b.y_range(), (1., t.edge.gamma_multiply(0.42)));
        }
        match self.page {
            Page::Explore => self.atlas_map(ui, c),
            Page::Analyze | Page::Trends => self.atlas_analysis(ui, c),
            Page::Saved => self.saved(ui, c),
            Page::Settings => self.appearance(ui, c),
        }
    }
    pub fn atlas_field(
        &mut self,
        ui: &mut Ui,
        c: &Canvas,
        b: Rect,
        menu: Menu,
        value: &str,
        size: f32,
    ) {
        let calendar = matches!(menu, Menu::Years | Menu::Period);
        let heading = size >= 18.;
        let mut b = b;
        if calendar {
            b.min.x -= 26.;
        }
        if !heading {
            b = Rect::from_center_size(b.center(), vec2(b.width(), 38.));
        }
        self.picker.anchor(menu, Source::Field, b);
        let res = hit(ui, b);
        let active = self.menu == Some(menu) && self.picker.origin == Some(Source::Field);
        let (shape, _) = control(
            &c.p,
            b,
            &res,
            if heading { Kind::Plain } else { Kind::Normal },
            active,
        );
        c.p.add(shape);
        let ink = if active || res.hovered() {
            tone().tab
        } else {
            tone().ink
        };
        if calendar {
            c.icon(13, b.left_center() + vec2(19., 0.), 16., tone().mute);
        }
        let pad = if calendar {
            35.
        } else if heading {
            0.
        } else {
            11.
        };
        let label = address::fit(&c.p, tr(value), size, b.width() - pad - 28.);
        text(&c.p, b.left() + pad, b.center().y, label, size, ink);
        chevron(&c.p, &res, b, active);
        if res.clicked() {
            self.open_at(menu, Source::Field);
        }
    }
    fn atlas_map(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let view = ui.max_rect();
        let b = map_rect(view, self.compact);
        let x = b.right() + 32.;
        let bottom = b.bottom();
        let mut fx = Motion::new(self, p);
        let search = r(124., 28., 320., 40.);
        let glass = |rect: Rect| {
            p.rect(
                rect,
                CONTROL_RADIUS,
                tone().surface,
                (1., tone().edge.gamma_multiply(0.65)),
                StrokeKind::Inside,
            );
        };
        let search_res = hit(ui, search);
        let active = self.menu == Some(Menu::City) && self.picker.origin == Some(Source::Search);
        p.add(control(p, search, &search_res, Kind::Normal, active).0);
        self.picker.anchor(Menu::City, Source::Search, search);
        c.icon(5, search.left_center() + vec2(23., 0.), 18., tone().mute);
        text(
            p,
            168.,
            48.,
            "Search city, street or address",
            13.5,
            tone().mute,
        );
        c.icon(11, search.right_center() - vec2(22., 0.), 17., tone().mute);
        if search_res.clicked() {
            self.open_at(Menu::City, Source::Search);
        }
        let fit = r(b.right() - 130., 28., 103., 40.);
        if c.button(ui, fit, Some(11), "Fit map", Kind::Normal) {
            self.camera.fit(ui.ctx(), self.compact);
        }
        glass(r(b.right() - 69., 84., 42., 84.));
        for i in 0..2 {
            if c.button(
                ui,
                r(b.right() - 69., 84. + 42. * i as f32, 42., 42.),
                Some(6 + i),
                "",
                Kind::Plain,
            ) {
                self.camera.zoom_by(
                    ui.ctx(),
                    b.center(),
                    if i == 0 { 1.8 } else { 1. / 1.8 },
                    false,
                );
            }
        }
        let bot = r(124., bottom - 78., 254., 44.);
        glass(bot);
        if c.button(
            ui,
            r(124., bot.top(), 125., 44.),
            Some(18),
            if self.compact {
                "Show panel"
            } else {
                "Map only"
            },
            Kind::Plain,
        ) {
            self.compact = !self.compact;
            self.camera.fit(ui.ctx(), self.compact);
        }
        let streets = r(249., bot.top(), 129., 44.);
        self.picker.anchor(Menu::City, Source::Streets, streets);
        if c.button(ui, streets, Some(10), "Streets", Kind::Plain) {
            if let Some(loc) = self.query.primary {
                let old = self.camera.uv;
                self.camera.streets(loc, self.compact);
                self.camera.transition_from(ui.ctx(), old, false);
            } else {
                self.open_at(Menu::City, Source::Streets);
            }
        }
        if self.compact {
            return;
        }
        fx.panel(0., vec2(5., 0.));
        let title = self
            .query
            .primary
            .map(|q| self.addresses.name(q))
            .unwrap_or_else(|| "Select location".into());
        self.atlas_field(
            ui,
            c,
            r(x, 27., 250., 48.),
            Menu::City,
            &title,
            if title.chars().count() > 13 { 19. } else { 30. },
        );
        let save_rect = r(x + 266., 36., 37., 37.);
        if c.button(ui, save_rect, Some(3), "", Kind::Normal) {
            self.save(true)
        }
        let caption = self
            .query
            .primary
            .map(|loc| {
                let (_, lat, lon) = loc.info();
                format!("{}   ·   {}", locale::coords(lat, lon, 2), tr("Ukraine"))
            })
            .unwrap_or("Click the map or search an address".into());
        text(p, x, 89., caption, 13., tone().mute);
        self.atlas_field(
            ui,
            c,
            r(x + 26., 116., 278., 40.),
            Menu::Period,
            &date_range(self.query),
            14.,
        );
        line(p, x, 174., 303.);
        fx.item(70.);
        let u = units::current();
        text(p, x, 211., "Mean temperature", 16., tone().ink);
        end(p, x + 303., 211., "Monthly", 13., tone().mute);
        if let Some(city) = self.current().map(|r| &r.cities[0]) {
            let stats = city.stats.as_ref().unwrap();
            summary(
                p,
                x,
                257.,
                &format!("{:.1}", u.value(0, stats.avg)),
                u.label(0),
                42.,
                tone().ink,
            );
            let a = r(x + 29., 300., 264., bottom - 718.);
            let data = u.series(0, analytics::group(&city.daily, 1, 0, [1, 9999], false));
            let query = self.query.request().unwrap();
            let mut timeline = self
                .atlas
                .monthly
                .filter(|(q, _)| *q == query)
                .map(|(_, z)| z)
                .unwrap_or_default();
            analytics::monthly_plot(
                ui,
                c,
                &mut timeline,
                a,
                &data,
                fx.series(10., "atlas-month", self.query.primary),
            );
            for (y, label, (value, date)) in [
                (bottom - 371., "Lowest daily mean", &stats.min),
                (bottom - 347., "Highest daily mean", &stats.max),
            ] {
                text(p, x, y, label, 13., tone().mute);
                end(p, x + 228., y, locale::stored_date(date), 12., tone().mute);
                end(p, x + 303., y, u.format(0, *value), 13., tone().ink);
            }
            line(p, x, bottom - 327., 303.);
            let m = analytics::metrics(city);
            for (i, (name, v, metric)) in [
                ("Total precipitation", m[0], 1),
                ("Mean wind speed", m[2], 2),
                ("Mean solar energy", m[3], 3),
                ("Mean humidity", m[6], 4),
            ]
            .into_iter()
            .enumerate()
            {
                let y =
                    bottom - 303. + 38. * i as f32 + (i as f32 - 1.5) * interface::density() * 6.;
                c.icon([15, 16, 17, 15][i], pos2(x + 8., y), 16., tone().mute);
                text(p, x + 26., y, name, 14., tone().mute);
                end(
                    p,
                    x + 303.,
                    y,
                    v.map_or_else(|| "—".to_owned(), |v| u.format(metric, v)),
                    14.,
                    tone().ink,
                );
            }
            text(
                p,
                x,
                bottom - 141.,
                locale::msg(
                    "{0} of {1} days with data",
                    &[&stats.count.to_string(), &city.daily.len().to_string()],
                ),
                13.,
                tone().mute,
            );
            self.atlas.monthly = Some((query, timeline));
        } else {
            summary(p, x, 257., "—", u.label(0), 42., tone().mute);
            center(
                p,
                pos2(x + 151., 407.),
                if self.pending.is_some() {
                    "Loading observations…"
                } else if self.query.primary.is_some() {
                    "Load data to see the monthly chart"
                } else {
                    "Choose a point in Ukraine"
                },
                14.,
                tone().mute,
            );
            if c.button(
                ui,
                r(x, 455., 303., 43.),
                Some(10),
                if self.query.primary.is_some() {
                    "Load data"
                } else {
                    "Select location"
                },
                Kind::Gold,
            ) {
                self.load(ui.ctx(), false);
            }
        }
        fx.item(95.);
        if c.button(
            ui,
            r(x, bottom - 124., 303., 42.),
            Some(1),
            "Compare locations",
            Kind::Gold,
        ) {
            self.page = Page::Analyze;
        }
        if c.button(
            ui,
            r(x, bottom - 72., 303., 42.),
            Some(2),
            "View climate trends",
            Kind::Normal,
        ) {
            if self.query.primary != self.trends.city {
                self.trends.zoom = Default::default();
                self.trends.city = self.query.primary;
            }
            self.page = Page::Trends;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monthly_chart_draws_between_months_without_bridging_gaps() {
        let ctx = Context::default();
        fonts(&ctx);
        let frame = |next, progress| {
            let output = ctx.run(RawInput::default(), |ctx| {
                analytics::sparkline(
                    &ctx.layer_painter(LayerId::background()),
                    analytics::PlotView::default(),
                    r(40., 50., 200., 100.),
                    &vec![(24288, 1.), (next, 4.)],
                    progress,
                );
            });
            output.shapes.into_iter().find_map(|s| match s.shape {
                Shape::LineSegment { points, stroke } if stroke.width == 2. => Some(points[1].x),
                _ => None,
            })
        };
        assert_eq!(frame(24289, 0.5), Some(140.));
        assert_eq!(frame(24290, 1.), None);
    }
    #[test]
    fn monthly_long_range_zoom_pan_and_reset() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        let report = data::archived_trend();
        app.state.query = report.query.into();
        app.state.report = Some(report);
        let mut frame = |time, events| {
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(0., 0., 1440., 900.)),
                ..Default::default()
            };
            let out = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            let mut labels = vec![];
            for shape in out.shapes {
                if let Shape::Text(t) = shape.shape
                    && t.pos.x > 1100.
                    && (500. ..520.).contains(&t.pos.y)
                {
                    labels.push((
                        t.pos.x,
                        t.pos.x + t.galley.size().x,
                        t.galley.text().to_string(),
                    ));
                }
            }
            assert!(
                labels.windows(2).all(|w| w[0].1 + 7. <= w[1].0),
                "{labels:?}"
            );
            (app.state.atlas.monthly.unwrap().1.view, labels)
        };
        let point = pos2(1266., 375.);
        frame(0., vec![]);
        let (_, labels) = frame(2., vec![Event::PointerMoved(point)]);
        assert!(
            labels.len() >= 3 && labels.iter().all(|l| l.2.parse::<i32>().is_ok()),
            "{labels:?}"
        );
        let wheel = || Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 350.),
            modifiers: Modifiers::NONE,
        };
        frame(2.1, vec![wheel()]);
        let during = frame(2.2, vec![]).0;
        let zoomed = frame(2.5, vec![]).0;
        assert!(zoomed.span < during.span && during.span < 1.);
        frame(2.6, vec![wheel()]);
        let (detail, labels) = frame(3., vec![]);
        assert!(
            labels.iter().any(|l| l.2.parse::<i32>().is_err()),
            "{labels:?}"
        );
        let click = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(3.1, vec![click(point, true)]);
        let moved = point + vec2(45., 0.);
        assert!(frame(3.2, vec![Event::PointerMoved(moved)]).0.left < detail.left);
        frame(3.3, vec![click(moved, false)]);
        let reset = pos2(1392., 257.);
        frame(4., vec![Event::PointerMoved(reset)]);
        frame(4.1, vec![click(reset, true)]);
        frame(4.2, vec![click(reset, false)]);
        assert_eq!(frame(5.5, vec![]).0, zoom::Axis::default());
    }

    #[test]
    fn monthly_point_tooltip_tracks_pointer_and_disappears() {
        for temperature in 0..3 {
            check_monthly_tooltip(temperature);
        }
        locale::boot();
    }
    fn check_monthly_tooltip(temperature: usize) {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        app.state.demo();
        let u = units::Units {
            temperature,
            ..Default::default()
        };
        locale::set(locale::Preferences {
            language: 1,
            units: u,
            interface: interface::Options {
                tooltips: temperature != 1,
                ..Default::default()
            },
            ..Default::default()
        });
        app.state.page = Page::Explore;
        let mut frame = |time, pt| {
            let input = RawInput {
                time: Some(time),
                events: vec![Event::PointerMoved(pt)],
                screen_rect: Some(r(0., 0., 1440., 900.)),
                ..Default::default()
            };
            ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx))
        };
        let _ = frame(1., Pos2::ZERO);
        let out = frame(3., Pos2::ZERO);
        let dots: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Circle(c)
                    if c.center.x >= 1133.
                        && (341. ..494.).contains(&c.center.y)
                        && c.radius == 3. =>
                {
                    Some(c.center)
                }
                _ => None,
            })
            .collect();
        assert_eq!(dots.len(), 12);
        let values = |out: FullOutput| {
            out.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text().contains("2025   ·") => {
                        Some(t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        for (i, month) in [(0, "Jan"), (2, "Mar"), (11, "Dec")] {
            let point = dots[i] - vec2(0., window::HEIGHT);
            let _ = frame(4. + i as f64, point);
            let tips = values(frame(4.2 + i as f64, point));
            assert_eq!(tips.len(), 1);
            assert!(tips[0].starts_with(month) && tips[0].ends_with(u.label(0)));
        }
        assert_eq!(values(frame(16., Pos2::ZERO)).len(), 1);
        assert!(values(frame(16.2, Pos2::ZERO)).is_empty());
    }

    #[test]
    fn atlas_demo_and_navigation() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        assert!(app.state.atlas.enabled && app.state.query.primary.is_none());
        let mut time = 0.;
        let mut frame = |app: &mut Explorer, events| {
            time += 0.15;
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(0., 0., 1440., 900.)),
                ..Default::default()
            };
            let _ = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
        };
        let click = |frame: &mut dyn FnMut(&mut Explorer, Vec<Event>), app: &mut Explorer, x, y| {
            let pos = pos2(x, y);
            for _ in 0..2 {
                frame(app, vec![Event::PointerMoved(pos)]);
            }
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            frame(app, vec![]);
        };
        click(&mut frame, &mut app, 48., 841.);
        assert!(app.state.page == Page::Settings);
        click(&mut frame, &mut app, 48., 420.);
        assert!(app.state.page == Page::Saved);
        click(&mut frame, &mut app, 961., 46.);
        assert!(app.state.page == Page::Analyze);
        let current = app.state.current().unwrap();
        assert_eq!(current.cities.len(), 2);
        for (i, target) in [621.91, 634.86].into_iter().enumerate() {
            assert!((analytics::metrics(&current.cities[i])[0].unwrap() - target).abs() < 0.01);
        }
        let selected = app.state.query;
        click(&mut frame, &mut app, 48., 841.);
        for i in THEME_ORDER {
            if i == NOIR {
                let pos = pos2(500., 490.);
                frame(
                    &mut app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::MouseWheel {
                            unit: MouseWheelUnit::Point,
                            delta: vec2(0., -1600.),
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                for _ in 0..10 {
                    frame(&mut app, vec![]);
                }
                assert!(app.state.atlas.theme_scroll > 400.);
            }
            let center = appearance::card_rect(vec2(1440., 900.), i).center()
                - vec2(0., app.state.atlas.theme_scroll);
            click(&mut frame, &mut app, center.x, center.y);
            click(&mut frame, &mut app, 884., 52.);
            assert_eq!(palette(), i);
            assert_eq!(app.art.theme_id, i);
        }
        assert_eq!(app.state.query, selected);
        click(&mut frame, &mut app, 330., 117.);
        assert_eq!(app.state.atlas.tab, SettingsTab::Language);
        click(&mut frame, &mut app, 705., 253.);
        assert!(locale::uk());
        assert_eq!(tr("Settings"), "Налаштування");
        assert_eq!(app.state.query, selected);
        assert!(app.state.current().is_some());
        click(&mut frame, &mut app, 722., 357.);
        click(&mut frame, &mut app, 709., 463.);
        click(&mut frame, &mut app, 709., 569.);
        assert_eq!(
            locale::prefs(),
            locale::Preferences {
                language: 2,
                date: 3,
                decimal: 2,
                sunday: true,
                ..Default::default()
            }
        );
        click(&mut frame, &mut app, 1250., 819.);
        assert_eq!(locale::prefs(), Default::default());
        click(&mut frame, &mut app, 504., 117.);
        assert_eq!(app.state.atlas.tab, SettingsTab::Units);
        click(&mut frame, &mut app, 705., 246.);
        assert!(locale::prefs().custom_active);
        assert_eq!(units::current(), units::Units::METRIC);
        click(&mut frame, &mut app, 475., 246.);
        assert_eq!(units::current(), units::Units::IMPERIAL);
        click(&mut frame, &mut app, 710., 365.);
        click(&mut frame, &mut app, 475., 569.);
        click(&mut frame, &mut app, 680., 675.);
        let custom = units::Units {
            temperature: 2,
            rain: 1,
            wind: 1,
            solar: 1,
        };
        assert_eq!(units::current(), custom);
        assert!(locale::prefs().custom_active);
        for (x, expected) in [(250., units::Units::METRIC), (475., units::Units::IMPERIAL)] {
            click(&mut frame, &mut app, x, 246.);
            assert_eq!(units::current(), expected);
            assert!(!locale::prefs().custom_active);
            click(&mut frame, &mut app, 705., 246.);
            assert_eq!(units::current(), custom);
        }
        assert_eq!(app.state.query, selected);
        assert!(app.state.pending.is_none());
        assert!(
            (analytics::metrics(&app.state.current().unwrap().cities[0])[0].unwrap() - 621.91)
                .abs()
                < 0.01
        );
        click(&mut frame, &mut app, 330., 117.);
        click(&mut frame, &mut app, 1250., 819.);
        assert_eq!(units::current(), custom);
        click(&mut frame, &mut app, 504., 117.);
        click(&mut frame, &mut app, 1250., 819.);
        assert_eq!(units::current(), units::Units::METRIC);
        assert!(!locale::prefs().custom_active);
        assert_eq!(locale::prefs().custom_units, Some(custom));
        click(&mut frame, &mut app, 592., 117.);
        assert_eq!(app.state.atlas.tab, SettingsTab::Map);
        let main_view = app.state.camera.uv;
        let original = app.state.atlas.preview.unwrap().uv;
        click(&mut frame, &mut app, 1364., 272.);
        click(&mut frame, &mut app, 795., 214.);
        assert!(app.state.atlas.preview.unwrap().uv.width() < original.width());
        assert_eq!(main_view, app.state.camera.uv);
        click(&mut frame, &mut app, 795., 288.);
        click(&mut frame, &mut app, 710., 416.);
        click(&mut frame, &mut app, 806., 537.);
        click(&mut frame, &mut app, 798., 656.);
        let options = locale::prefs().map;
        assert!(!options.labels && !options.borders && !options.remember);
        assert_eq!(options.language, 2);
        assert_eq!(options.sensitivity, 200);
        click(&mut frame, &mut app, 1300., 672.);
        click(&mut frame, &mut app, 1250., 819.);
        assert_eq!(locale::prefs().map, map::Options::default());
        assert_eq!(app.state.atlas.preview.unwrap().uv, original);
        assert_eq!(locale::prefs().custom_units, Some(custom));
        click(&mut frame, &mut app, 48., 240.);
        click(&mut frame, &mut app, 208., 190.);
        assert!(app.state.menu == Some(Menu::Aggregation));
        click(&mut frame, &mut app, 208., 283.);
        assert_eq!(app.state.aggregation, 1);
        click(&mut frame, &mut app, 450., 120.);
        assert_eq!(app.state.metric, 2);
        click(&mut frame, &mut app, 45., 331.);
        assert!(app.state.page == Page::Trends);
        assert!(app.state.trends.current().is_some());
        click(&mut frame, &mut app, 420., 189.);
        assert!(app.state.menu == Some(Menu::Season));
        click(&mut frame, &mut app, 420., 282.);
        assert_eq!(app.state.trends.season, 1);
        click(&mut frame, &mut app, 45., 417.);
        assert!(app.state.page == Page::Saved);
        click(&mut frame, &mut app, 288., 118.);
        click(&mut frame, &mut app, 45., 156.);
        assert!(app.state.page == Page::Explore);
        let query = app.state.query;
        click(&mut frame, &mut app, 235., 48.);
        assert!(app.state.menu == Some(Menu::City));
        assert_eq!(app.state.query, query);
    }
    #[test]
    fn settings_keyboard_preserves_the_report_and_layout() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut state = State::atlas_boot(&ctx);
        state.demo();
        let query = state.query;
        state.atlas.previous = Some(state.page);
        state.page = Page::Settings;
        let original = palette();
        let mut app = Explorer {
            state,
            art: Art::new(&ctx),
        };
        for (n, key) in [Key::F8, Key::F6, Key::Escape].into_iter().enumerate() {
            let input = RawInput {
                screen_rect: Some(r(0., 0., 1440., 900.)),
                time: Some(n as f64),
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            assert!(app.state.atlas.enabled && app.state.camera.atlas);
            assert_eq!(app.state.query, query);
            assert!(app.state.current().is_some());
            assert!(
                app.state.page
                    == if key == Key::Escape {
                        Page::Analyze
                    } else {
                        Page::Settings
                    }
            );
        }
        assert_eq!(palette(), next_theme(original));
    }
    #[test]
    fn system_thumb_moves_on_press_and_reverts_if_cancelled() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut state = State::atlas_boot(&ctx);
        state.page = Page::Settings;
        let mut app = Explorer {
            state,
            art: Art::new(&ctx),
        };
        let size = vec2(1440., 900.);
        let track = appearance::switch_center(size);
        let card = appearance::card_rect(size, 1).center();
        let mut time = 0.;
        let mut draw = |app: &mut Explorer, pos: Pos2, pressed: Option<bool>| {
            time += 1. / 60.;
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let input = RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                system_theme: Some(Theme::Dark),
                ..Default::default()
            };
            let out = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Circle(c)
                        if (c.center.y - track.y - window::HEIGHT).abs() < 0.1
                            && c.radius == 8. =>
                    {
                        Some(c.center.x)
                    }
                    _ => None,
                })
                .expect("live switch thumb")
        };
        let off = draw(&mut app, track, None);
        draw(&mut app, track, None);
        assert!(draw(&mut app, track, Some(true)) > off);
        assert!(!app.state.atlas.follow_system);
        draw(&mut app, card, None);
        draw(&mut app, card, Some(false));
        for _ in 0..18 {
            draw(&mut app, track, None);
        }
        assert!(!app.state.atlas.follow_system);
        assert_eq!(draw(&mut app, track, None), off);
        draw(&mut app, track, Some(true));
        draw(&mut app, track, Some(false));
        assert!(app.state.atlas.follow_system);
        for _ in 0..20 {
            draw(&mut app, card, None);
        }
        let on = draw(&mut app, card, None);
        assert!(on - off > 17.);
        assert!(draw(&mut app, card, Some(true)) < on);
        assert!(app.state.atlas.follow_system);
        draw(&mut app, card, Some(false));
        draw(&mut app, card, None);
        assert!(!app.state.atlas.follow_system);
    }
    #[test]
    fn follow_windows_and_override_without_changing_the_report() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut state = State::atlas_boot(&ctx);
        state.demo();
        state.page = Page::Settings;
        let mut app = Explorer {
            state,
            art: Art::new(&ctx),
        };
        let mut time = 0.;
        let mut frame = |app: &mut Explorer, theme, events| {
            time += 0.3;
            let raw = RawInput {
                screen_rect: Some(r(0., 0., 1440., 900.)),
                system_theme: Some(theme),
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run(window::windowed(&ctx, raw), |ctx| app.frame(ctx));
        };
        let pos = appearance::switch_center(vec2(1440., 900.));
        for _ in 0..2 {
            frame(&mut app, Theme::Light, vec![Event::PointerMoved(pos)]);
        }
        for pressed in [true, false] {
            frame(
                &mut app,
                Theme::Light,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert!(app.state.atlas.follow_system);
        for (theme, index) in [(Theme::Light, 0), (Theme::Dark, NOIR), (Theme::Light, 0)] {
            for _ in 0..2 {
                frame(&mut app, theme, vec![]);
            }
            assert_eq!(palette(), index);
            assert_eq!(app.art.theme_id, index);
            assert_eq!(ctx.style().visuals.dark_mode, theme == Theme::Dark);
        }
        app.state.atlas.next = Some(1);
        for _ in 0..3 {
            frame(&mut app, Theme::Dark, vec![]);
        }
        assert_eq!(palette(), 1);
        assert!(!app.state.atlas.follow_system);
        assert!(app.state.current().is_some());
    }
    #[test]
    fn full_hd_text_is_inside_window_at_windows_scales() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut state = State::atlas_boot(&ctx);
        state.demo();
        let mut app = Explorer {
            state,
            art: Art::new(&ctx),
        };
        let mut now = 0.;
        for family in 0..font_choices().len() {
            for (language, tab) in [1, 2].into_iter().flat_map(|l| {
                [
                    SettingsTab::Appearance,
                    SettingsTab::Language,
                    SettingsTab::Units,
                    SettingsTab::Map,
                    SettingsTab::Interface,
                    SettingsTab::Storage,
                    SettingsTab::Feedback,
                    SettingsTab::About,
                ]
                .map(|t| (l, t))
            }) {
                locale::set(locale::Preferences {
                    language,
                    interface: interface::Options {
                        font: family,
                        density: [1, 0, 2, 1][family],
                        ..Default::default()
                    },
                    units: if language == 2 {
                        units::Units {
                            temperature: 2,
                            rain: 1,
                            wind: 1,
                            solar: 1,
                        }
                    } else {
                        units::Units::IMPERIAL
                    },
                    ..Default::default()
                });
                app.state.atlas.tab = tab;
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    for page in [
                        Page::Explore,
                        Page::Analyze,
                        Page::Trends,
                        Page::Saved,
                        Page::Settings,
                    ] {
                        if tab != SettingsTab::Appearance && page != Page::Settings {
                            continue;
                        }
                        app.state.page = page;
                        for step in 0..4 {
                            let bounds = Rect::from_min_size(
                                Pos2::ZERO,
                                vec2(1920., 1080.) / (scale * ctx.zoom_factor()),
                            );
                            now += 2.;
                            let mut input = RawInput {
                                time: Some(now),
                                screen_rect: Some(bounds),
                                ..Default::default()
                            };
                            input
                                .viewports
                                .get_mut(&ViewportId::ROOT)
                                .unwrap()
                                .native_pixels_per_point = Some(scale);
                            let out = ctx.run(input, |ctx| app.frame(ctx));
                            if step != 3 {
                                continue;
                            }
                            assert!((out.pixels_per_point * bounds.height() - 1080.).abs() < 1.);
                            let mut n = 0;
                            let mut city_labels = [0; 5];
                            let mut labels: Vec<(Rect, String)> = Vec::new();
                            for shape in out.shapes {
                                let Shape::Text(t) = shape.shape else {
                                    continue;
                                };
                                let rect = Rect::from_min_size(t.pos, t.galley.size());
                                if !rect.intersects(shape.clip_rect) {
                                    continue;
                                }
                                n += 1;
                                let label = t.galley.text();
                                assert!(
                                    !t.galley.elided,
                                    "Truncated text at {scale}x, font {family}: {label}"
                                );
                                let clipped = rect.intersect(shape.clip_rect);
                                for (prev, txt) in &labels {
                                    let overlap = clipped.intersect(*prev);
                                    if overlap.width() > 1. && overlap.height() > 3. && txt != label
                                    {
                                        panic!(
                                            "Labels overlap at {scale}x, font {family}, {tab:?}: {txt} / {label}"
                                        );
                                    }
                                }
                                labels.push((clipped, label.to_owned()));
                                if page == Page::Settings {
                                    for (i, count) in city_labels.iter_mut().enumerate() {
                                        if t.galley.text() == locale::city(i) {
                                            *count += 1;
                                        }
                                    }
                                }
                                assert!(
                                    bounds.expand(1.).contains_rect(rect),
                                    "{} at {scale}x: {rect:?} / {bounds:?}",
                                    t.galley.text()
                                );
                                assert!(
                                    rect.height() * out.pixels_per_point >= 11.,
                                    "{} at {scale}x",
                                    t.galley.text()
                                );
                            }
                            assert!(n >= 10);
                            if page == Page::Settings
                                && !matches!(
                                    tab,
                                    SettingsTab::Map
                                        | SettingsTab::Interface
                                        | SettingsTab::Storage
                                        | SettingsTab::Feedback
                                        | SettingsTab::About
                                )
                            {
                                let maps = if tab == SettingsTab::Appearance {
                                    THEMES.len() / 2
                                } else {
                                    1
                                };
                                assert!(
                                    city_labels.iter().all(|&count| count >= maps),
                                    "Missing preview labels at {scale}x: {city_labels:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
        locale::boot();
    }
    #[test]
    fn atlas_all_themes_and_pages_render() {
        for (language, index) in
            (1..=2).flat_map(|lang| (0..THEMES.len()).map(move |index| (lang, index)))
        {
            locale::set(locale::Preferences {
                language,
                units: if language == 2 {
                    units::Units {
                        temperature: 2,
                        rain: 1,
                        wind: 1,
                        solar: 1,
                    }
                } else {
                    units::Units::IMPERIAL
                },
                ..Default::default()
            });
            let ctx = Context::default();
            fonts(&ctx);
            activate(index, &ctx);
            let mut state = State::new();
            state.camera.atlas = true;
            state.atlas.enabled = true;
            state.demo();
            let mut app = Explorer {
                state,
                art: Art::new(&ctx),
            };
            let mut time = 0.;
            for page in [
                Page::Analyze,
                Page::Explore,
                Page::Trends,
                Page::Saved,
                Page::Settings,
            ] {
                app.state.page = page;
                for (w, h) in [(1440., 900.), (1770., 900.), (1440., 1010.)] {
                    for m in 0..4 {
                        app.state.metric = m;
                        app.state.trends.metric = m;
                        time += 2.;
                        let input = RawInput {
                            time: Some(time),
                            screen_rect: Some(r(0., 0., w, h)),
                            ..Default::default()
                        };
                        let out = ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx));
                        assert!(out.shapes.len() > 15);
                        assert_eq!(app.art.theme_id, index);
                    }
                }
            }
        }
        locale::boot();
    }
}
