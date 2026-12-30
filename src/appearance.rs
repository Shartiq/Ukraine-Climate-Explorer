//! Theme picker for the Atlas layout. The previews use the same map art
//! and palette tokens as Explore, without switching the live theme to draw them.
use super::*;

const TABS_HEIGHT: f32 = 54.;
const HEADER_Y: f32 = 49.;

pub(super) struct ThemeSwitch {
    track: Rect,
    position: f32,
    highlight: bool,
}

impl ThemeSwitch {
    pub(super) fn paint(self, p: &Painter, offset: Vec2) {
        let track = self.track.translate(offset);
        let f = self.position;
        let t = tone();
        p.rect_filled(track, 11, t.mute.lerp_to_gamma(t.button, f));
        p.circle_filled(
            track.left_center() + vec2(11. + 18. * f, 0.),
            8.,
            t.paper.lerp_to_gamma(t.btntext, f),
        );
        if self.highlight {
            p.rect_stroke(track.expand(2.), 13, (1., t.tab), StrokeKind::Outside);
        }
    }
}

// Preview on press, commit on click. Dragging away cancels the preview.
fn pressed_inside(res: &Response) -> bool {
    res.is_pointer_button_down_on()
        && res.contains_pointer()
        && res.ctx.input(|i| i.pointer.primary_down())
}

fn thumb_position(ctx: &Context, on: bool) -> f32 {
    let target = if on { 1. } else { 0. };
    if interface::options().reduced {
        return target;
    }
    let dt = ctx.input(|i| i.stable_dt.min(1. / 30.)) * interface::speed();
    let value = ctx.data_mut(|data| {
        let f = data.get_temp_mut_or_insert_with(Id::new("system-theme-thumb"), || target);
        *f += (target - *f) * (1. - (-dt / 0.043).exp());
        if (target - *f).abs() < 0.005 {
            *f = target;
        }
        *f
    });
    if value != target {
        ctx.request_repaint();
    }
    value
}

pub(crate) fn switch_center(size: Vec2) -> Pos2 {
    pos2(
        card_rect(size, THEME_ORDER[THEME_ORDER.len() - 1]).right() - 206.,
        HEADER_Y,
    )
}

pub(super) fn gear(p: &Painter, center: Pos2, ink: Color32) {
    let mut path = Vec::new();
    for i in 0..8 {
        let step = std::f32::consts::TAU / 8.;
        for (phase, radius) in [(-0.32, 8.1), (-0.19, 10.5), (0.19, 10.5), (0.32, 8.1)] {
            path.push(center + Vec2::angled((i as f32 + phase) * step) * radius);
        }
    }
    p.add(Shape::closed_line(path, (1.65, ink)));
    p.circle_stroke(center, 3.3, (1.65, ink));
}

pub(crate) fn card_rect(size: Vec2, i: usize) -> Rect {
    let slot = THEME_ORDER.iter().position(|&id| id == i).unwrap();
    let gap = 18.;
    let total = (size.x - RAIL - 84.).min(1542.);
    let width = (total - gap) * 0.5;
    let height = ((size.y - HEAD - FOOT - 150.) * 0.5).clamp(252., 410.);
    let left = RAIL + (size.x - RAIL - total) * 0.5;
    let group = if THEMES[i].light { 0. } else { 56. };
    r(
        left + (slot % 2) as f32 * (width + gap),
        HEAD + 56. + (slot / 2) as f32 * (height + gap) + group,
        width,
        height,
    )
}

fn section_icon(p: &Painter, section: SettingsTab, center: Pos2, ink: Color32) {
    let stroke = Stroke::new(1.35_f32, ink);
    let at = |x, y| center + vec2(x, y);
    match section {
        SettingsTab::Appearance => {
            let outline = [
                (0., -7.),
                (3., -6.5),
                (5.5, -5.),
                (7., -2.),
                (7., 0.),
                (6., 2.),
                (4., 2.8),
                (2., 2.6),
                (1., 3.4),
                (1.5, 5.5),
                (0., 7.),
                (-3., 6.5),
                (-5.5, 4.5),
                (-7., 1.),
                (-6.5, -2.5),
                (-4., -5.5),
            ];
            p.add(Shape::closed_line(
                outline.into_iter().map(|(x, y)| at(x, y)).collect(),
                stroke,
            ));
            for (x, y) in [(-4., 1.), (-3., -2.5), (0., -4.), (3.5, -2.)] {
                p.circle_filled(at(x, y), 1., ink);
            }
        }
        SettingsTab::Language => {
            p.circle_stroke(center, 7., stroke);
            p.add(Shape::ellipse_stroke(center, vec2(3., 7.), stroke));
            p.line_segment([at(-7., 0.), at(7., 0.)], stroke);
        }
        SettingsTab::Feedback => about::feedback::Topic::Review.icon(p, center, ink),
        SettingsTab::About => {
            p.circle_stroke(center, 7.4, stroke);
            p.circle_filled(at(0., -3.3), 1., ink);
            p.line_segment([at(0., -0.5), at(0., 4.)], stroke);
        }
        SettingsTab::Storage => {
            p.add(Shape::ellipse_stroke(at(0., -5.), vec2(7., 2.7), stroke));
            for x in [-7., 7.] {
                p.line_segment([at(x, -5.), at(x, 5.)], stroke);
            }
            for y in [0., 5.] {
                p.add(Shape::line(
                    (0..=16)
                        .map(|i| {
                            let a = i as f32 * std::f32::consts::PI / 16.;
                            at(7. * a.cos(), y + 2.7 * a.sin())
                        })
                        .collect(),
                    stroke,
                ));
            }
        }
        SettingsTab::Interface => {
            p.rect_stroke(
                Rect::from_center_size(center, vec2(15., 13.)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(-2., -6.), at(-2., 6.)], stroke);
            p.line_segment([at(-2., -1.), at(7., -1.)], stroke);
        }
        SettingsTab::Map => {
            p.add(Shape::closed_line(
                vec![
                    at(-7., -5.),
                    at(-2., -7.),
                    at(3., -5.),
                    at(7., -7.),
                    at(7., 5.),
                    at(3., 7.),
                    at(-2., 5.),
                    at(-7., 7.),
                ],
                stroke,
            ));
            for (x, y) in [(-2., -7.), (3., -5.)] {
                p.line_segment([at(x, y), at(x, y + 12.)], stroke);
            }
        }
        SettingsTab::Units => {
            let q = |x: f32, y: f32| {
                at(
                    (x + y) * std::f32::consts::FRAC_1_SQRT_2,
                    (y - x) * std::f32::consts::FRAC_1_SQRT_2,
                )
            };
            p.add(Shape::closed_line(
                vec![q(-8., -3.), q(8., -3.), q(8., 3.), q(-8., 3.)],
                stroke,
            ));
            for x in [-4., 0., 4.] {
                p.line_segment([q(x, -3.), q(x, if x == 0. { 0. } else { -1. })], stroke);
            }
        }
    }
}

fn preview(p: &Painter, b: Rect, map: TextureId, t: Tone) {
    let split = b.left() + b.width() * 0.63;
    let left = Rect::from_min_max(b.min, pos2(split, b.bottom()));
    let side = Rect::from_min_max(pos2(split, b.top()), b.max);
    p.rect_filled(left, 0, t.paper);
    p.rect_filled(side, 0, t.surface);
    p.vline(split, b.y_range(), (1., t.grid));
    let width = (left.width() - 12.).min((left.height() - 12.) * 2.);
    let geo = Rect::from_center_size(left.center(), vec2(width, width * 0.5));
    p.image(map, geo, r(0., 0., 1., 1.), Color32::WHITE);
    let merc = |v: f64| v.to_radians().tan().asinh().to_degrees();
    for i in [0, 1, 2, 3, 4] {
        let (_, lat, lon) = CITIES[i];
        let name = locale::city(i);
        let pt = geo.center()
            + vec2((lon - 31.3) as f32, (merc(48.57) - merc(lat)) as f32) * (geo.height() / 13.4);
        if i == 0 {
            p.circle_stroke(pt, 8., (1.6, t.a));
            p.circle(pt, 4., t.a, (1., t.paper));
        } else {
            p.circle(pt, 2.8, t.ink, (1., t.paper));
        }
        let label_y = match i {
            0 => -19.,
            4 => 13., // Keep Dnipro below its marker, clear of Kharkiv.
            _ => -13.,
        };
        center(
            p,
            pt + vec2(if i == 4 { 12. } else { 0. }, label_y),
            name,
            11.5,
            t.ink,
        );
    }
    let x = side.left() + 20.;
    let y = side.top() + 22.;
    text(p, x, y, locale::city(0), 18., t.ink);
    text(p, x, y + 27., "Mean temperature", 12., t.mute);
    text(p, x, y + 57., units::current().format(0, 9.3), 28., t.ink);
    let chart = Rect::from_min_max(pos2(x, y + 83.), side.right_bottom() - vec2(20., 20.));
    for i in 0..=3 {
        p.hline(
            chart.x_range(),
            chart.top() + i as f32 * chart.height() / 3.,
            (1., t.grid),
        );
    }
    // Monthly means in the bundled Kyiv example, rounded for the thumbnail.
    let points: Vec<_> = [
        -0.1, -5., 5.6, 9.7, 13.2, 18.6, 22.5, 19.6, 16., 8., 4.6, -1.,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, v)| {
        pos2(
            chart.left() + chart.width() * i as f32 / 11.,
            chart.bottom() - (v + 6.) / 30. * chart.height(),
        )
    })
    .collect();
    p.add(Shape::line(points.clone(), (1.9, t.a)));
    for pt in points {
        p.circle_filled(pt, 2.4, t.a);
    }
}

impl State {
    pub(super) fn appearance(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let size = ui.max_rect().size();
        let t = tone();
        let mut fx = Motion::new(self, p);
        let first = card_rect(size, 0);
        let last = card_rect(size, THEME_ORDER[THEME_ORDER.len() - 1]);
        let x = first.left();
        let right = last.right();
        fx.header(self);
        text(p, x, 49., "Settings", 30., t.ink);
        let mut tab_x = x;
        let tabs = [
            (SettingsTab::Appearance, "Appearance"),
            (SettingsTab::Language, "Language & Region"),
            (SettingsTab::Units, "Units"),
            (SettingsTab::Map, "Map"),
            (SettingsTab::Interface, "Interface"),
            (SettingsTab::Storage, "Data & Storage"),
            (SettingsTab::Feedback, "Feedback"),
            (SettingsTab::About, "About"),
        ]
        .map(|(section, label)| {
            let w = p
                .layout_no_wrap(tr(label).to_owned(), font(14.), t.ink)
                .size()
                .x
                .ceil()
                + 25.;
            (section, label, w)
        });
        let gap = ((right - x - tabs.iter().map(|t| t.2).sum::<f32>()) / (tabs.len() - 1) as f32)
            .clamp(10., 36.);
        for (section, label, w) in tabs {
            let active = self.atlas.tab == section;
            if tab_with_icon(
                ui,
                c,
                r(tab_x, HEAD - TABS_HEIGHT, w, TABS_HEIGHT),
                Some(|pt, col| section_icon(p, section, pt, col)),
                label,
                active,
            ) && !active
            {
                self.atlas.tab = section;
                self.entered = ui.input(|i| i.time);
                ui.ctx().request_repaint();
            }
            if section == SettingsTab::About && self.updates.available() {
                p.circle_filled(
                    pos2(tab_x + w + 7., HEAD - TABS_HEIGHT / 2. - 6.),
                    3.,
                    t.tab,
                );
            }
            tab_x += w + gap;
        }
        if self.atlas.tab != SettingsTab::Appearance {
            fx.finish();
        }
        if self.atlas.tab == SettingsTab::Interface {
            self.interface_settings(ui, c, x, right, size.y);
            return;
        }
        let footer_y = (size.y - FOOT - 51.).min(850.);
        if self.atlas.tab == SettingsTab::Feedback {
            self.feedback_page(ui, c, x, right);
            return;
        }
        if self.atlas.tab == SettingsTab::About {
            self.about_page(ui, c, x, right, footer_y);
            return;
        }
        if self.atlas.tab == SettingsTab::Storage {
            self.storage_page(ui, c, x, right, footer_y);
            return;
        }
        if self.atlas.tab == SettingsTab::Map {
            self.map_settings(ui, c, x, right, footer_y);
            return;
        }
        if self.atlas.tab == SettingsTab::Units {
            self.unit_settings(ui, c, x, right, footer_y);
            return;
        }
        if self.atlas.tab == SettingsTab::Language {
            self.region_settings(ui, c, x, right, footer_y);
            return;
        }
        if c.button(
            ui,
            r(right - 160., HEADER_Y - 18., 160., 36.),
            None,
            "Cycle themes   F6",
            Kind::Normal,
        ) {
            self.atlas.next = Some(next_theme(self.atlas.reveal.target()));
            self.atlas.follow_card = self.atlas.next;
            ui.ctx().request_repaint();
        }
        let toggle = r(right - 425., HEADER_Y - 18., 240., 36.);
        let res = hit(ui, toggle);
        if res.clicked() {
            self.atlas.toggle_system();
            ui.ctx().request_repaint();
        }
        let mut preview_system = self.atlas.follow_system ^ pressed_inside(&res);
        let highlight = res.has_focus() || res.hovered();
        let track = Rect::from_center_size(switch_center(size), vec2(40., 22.));
        end(
            p,
            track.left() - 12.,
            toggle.center().y,
            "Follow system theme",
            14.,
            t.ink,
        );
        hover_hint(ui, &res, "Glacier in light mode, Noir in dark mode");
        fx.finish();
        let viewport = r(
            x - 3.,
            HEAD + 1.,
            right - x + 24.,
            size.y - FOOT - HEAD - 9.,
        );
        let mut list = ui.new_child(UiBuilder::new().max_rect(viewport));
        list.set_clip_rect(viewport.intersect(ui.clip_rect()));
        list.spacing_mut().scroll.floating = false;
        list.spacing_mut().scroll.bar_width = 6.;
        list.visuals_mut().widgets.inactive.bg_fill = t.edge;
        list.visuals_mut().widgets.inactive.fg_stroke.color = t.mute;
        // At the lower stop align the dark heading with the light heading.
        let dark_top = card_rect(size, NOIR).top() - first.top();
        let content = (last.bottom() + 22. - viewport.top())
            .max((dark_top + viewport.height()).min(last.bottom() + 82. - viewport.top()));
        let limit = (content - viewport.height()).max(0.);
        let mut offset = self.atlas.theme_scroll.min(limit);
        if let Some(index) = self.atlas.follow_card.take() {
            let target = card_rect(size, index).translate(vec2(0., -offset));
            if !viewport.contains_rect(target) {
                offset = if THEMES[index].light { 0. } else { limit };
            }
        }
        let scroll = ScrollArea::vertical()
            .id_salt("theme-list")
            .auto_shrink([false, false])
            .vertical_scroll_offset(offset)
            .show_viewport(&mut list, |ui, visible| {
                ui.set_min_height(content);
                let offset = visible.top();
                let painter = ui.painter().with_clip_rect(viewport);
                let p = &painter;
                for (slot, i) in THEME_ORDER.into_iter().enumerate() {
                    let theme = THEMES[i];
                    fx.panel(20. + slot as f32 * 34., vec2(0., 6.));
                    let rect = card_rect(size, i).translate(vec2(0., -offset));
                    if slot == 0 || i == NOIR {
                        let label = if theme.light {
                            "Light themes"
                        } else {
                            "Dark themes"
                        };
                        let cy = rect.top() - 28.;
                        text(p, x, cy, label, 17., t.ink);
                        let label_width = p
                            .layout_no_wrap(tr(label).into(), font(17.), t.ink)
                            .size()
                            .x;
                        p.hline(x + label_width + 18. ..=right, cy, (1., t.grid));
                    }
                    let response = hit(ui, rect);
                    if pressed_inside(&response) {
                        preview_system = false;
                    }
                    let selected = palette() == i;
                    let hover = ui.ctx().animate_bool_with_time(
                        response.id.with("palette hover"),
                        response.hovered() || response.has_focus(),
                        crate::interface::duration(0.18),
                    );
                    let press = ui.ctx().animate_bool_with_time(
                        response.id.with("palette press"),
                        response.is_pointer_button_down_on(),
                        crate::interface::duration(0.12),
                    );
                    let b = rect
                        .translate(vec2(0., interface::travel(-hover * 2.)))
                        .shrink(interface::travel(press * 1.6));
                    let color = if selected {
                        theme.tab
                    } else {
                        theme.edge.lerp_to_gamma(theme.tab, hover * 0.72)
                    };
                    p.rect_filled(b, 11, theme.paper);
                    let view = Rect::from_min_max(b.min + vec2(7., 7.), b.max - vec2(7., 56.));
                    preview(p, view, c.art.mini(ui.ctx(), i), theme);
                    p.rect_stroke(
                        b,
                        11,
                        (if selected { 2. } else { 1. }, color),
                        StrokeKind::Inside,
                    );
                    let y = b.bottom() - 28.;
                    let mark = pos2(b.left() + 28., y);
                    if selected {
                        p.circle_filled(mark, 10., theme.tab);
                        p.add(Shape::line(
                            vec![
                                mark + vec2(-4., 0.),
                                mark + vec2(-1., 3.),
                                mark + vec2(4.5, -3.),
                            ],
                            (1.9, theme.paper),
                        ));
                    } else {
                        p.circle_stroke(mark, 9., (1.5, color.lerp_to_gamma(theme.mute, 0.35)));
                    }
                    text(p, b.left() + 49., y, theme.name, 16., theme.ink);
                    end(
                        p,
                        b.right() - 21.,
                        y,
                        if theme.light { "Light" } else { "Dark" },
                        13.,
                        theme.mute,
                    );
                    if response.clicked() {
                        self.atlas.next = Some(i);
                        ui.ctx().request_repaint();
                    }
                }
                fx.finish();
            });
        self.atlas.theme_scroll = scroll.state.offset.y;
        let switch = ThemeSwitch {
            track,
            highlight,
            position: thumb_position(ui.ctx(), preview_system && self.atlas.next.is_none()),
        };
        if self.message.is_some() {
            switch.paint(p, Vec2::ZERO);
        } else {
            self.atlas.switch = Some(switch);
        }
    }
}

impl State {
    fn region_settings(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, bottom: f32) {
        let p = &c.p;
        let mut fx = Motion::new(self, p);
        let mut value = locale::prefs();
        let t = tone();
        let width = (right - x) * 0.54;
        let start = x + width + 74.;
        let title = if locale::system_uk() {
            "Українська"
        } else {
            "English"
        };
        end(
            p,
            right,
            HEADER_Y,
            format!("{}   ·   {title}", tr("System language")),
            13.,
            t.mute,
        );
        fx.panel(0., vec2(0., 5.));
        let mut week = value.sunday as usize;
        for (i, (label, choices, current)) in [
            (
                "Language",
                &["System", "English", "Українська"][..],
                &mut value.language,
            ),
            (
                "Date format",
                &["Automatic", "31.12.2025", "12/31/2025", "2025-12-31"][..],
                &mut value.date,
            ),
            (
                "Decimal separator",
                &["Automatic", "Period (1.5)", "Comma (1,5)"][..],
                &mut value.decimal,
            ),
            (
                "First day of the week",
                &["Monday", "Sunday"][..],
                &mut week,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 205. + i as f32 * (106. + interface::density() * 6.);
            fx.item(i as f32 * 35.);
            choice_row(ui, p, pos2(x, y), width, label, choices, current);
        }
        value.sunday = week == 1;
        fx.panel(60., vec2(6., 0.));
        p.vline(start - 37., 189. ..=bottom - 94., (1., t.grid));
        text(p, start, 207., "Preview", 17., t.ink);
        end(p, right, 207., "Sample data", 13., t.mute);
        let b = r(start, 238., right - start, 202.);
        preview(p, b, c.art.mini(ui.ctx(), c.art.theme_id), t);
        for (i, (key, v)) in [
            ("Date format", date_range(Selection::default())),
            ("Total precipitation", value.units.format(1, 621.9)),
            ("Mean wind speed", value.units.format(2, 3.)),
            ("Mean humidity", locale::number("77.2 %".into())),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 474. + i as f32 * 42.;
            preview_row(c, start, right, y, Some([13, 15, 16, 15][i]), key, v);
        }
        fx.panel(115., vec2(0., 3.));
        line(p, x, bottom - 43., right - x);
        text(
            p,
            x,
            bottom,
            "Automatic uses the language defaults.",
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 284., bottom - 20., 284., 40.),
            Some(12),
            "Reset to system defaults",
            Kind::Normal,
        ) {
            value = locale::Preferences {
                interface: value.interface,
                map: value.map,
                units: value.units,
                custom_units: value.custom_units,
                custom_active: value.custom_active,
                ..Default::default()
            };
        }
        if value != locale::prefs() {
            self.atlas.pending_locale = Some(value);
            ui.ctx().request_repaint();
        }
    }
}

fn preview_row(
    c: &Canvas,
    start: f32,
    right: f32,
    y: f32,
    icon: Option<usize>,
    label: &str,
    value: String,
) {
    let t = tone();
    if let Some(i) = icon {
        c.icon(i, pos2(start + 8., y), 16., t.mute);
    }
    text(
        &c.p,
        start + if icon.is_some() { 26. } else { 0. },
        y,
        label,
        14.,
        t.mute,
    );
    end(&c.p, right, y, value, 15., t.ink);
}

fn choice_row(
    ui: &mut Ui,
    p: &Painter,
    Pos2 { x, y }: Pos2,
    width: f32,
    label: &str,
    choices: &[&str],
    current: &mut usize,
) {
    let t = tone();
    text(p, x, y, label, 17., t.ink);
    let height = 42. + 6. * interface::density();
    let bar = r(x, y + 25., width, height);
    let step = (width - 8.) / choices.len() as f32;
    if t.light {
        p.rect_filled(bar, 8, t.paper.lerp_to_gamma(t.map, 0.16));
    } else {
        p.rect(
            bar,
            8,
            t.surface.lerp_to_gamma(t.grid, 0.68),
            (1., t.grid.lerp_to_gamma(t.edge, 0.32)),
            StrokeKind::Inside,
        );
    }
    let mut hovers = vec![];
    for j in 0..choices.len() {
        let b = r(x + 4. + step * j as f32, y + 29., step - 1., height - 8.);
        let res = hit(ui, b);
        if res.clicked() {
            *current = j;
        }
        let hover = ui.ctx().animate_bool_with_time(
            res.id.with("option"),
            res.hovered() || res.has_focus(),
            crate::interface::duration(0.15),
        );
        if j != *current && hover > 0. {
            p.rect_filled(b, 6, t.ink.gamma_multiply(0.065 * hover));
        }
        hovers.push(hover);
    }
    let at = ui.ctx().animate_value_with_time(
        Id::new(("settings-row", label)),
        *current as f32,
        crate::interface::duration(0.2),
    );
    let at = if interface::options().reduced {
        *current as f32
    } else {
        at
    };
    let mark = r(x + 4. + step * at, y + 29., step - 1., height - 8.);
    p.rect(
        mark,
        6,
        if t.light {
            t.surface
        } else {
            t.surface.lerp_to_gamma(t.tab, 0.19)
        },
        (1., t.tab.gamma_multiply(0.84)),
        StrokeKind::Inside,
    );
    let font_picker = label == "Interface font";
    for (j, label) in choices.iter().enumerate() {
        let ink = if j == *current {
            t.tab
        } else {
            t.mute.lerp_to_gamma(t.ink, hovers[j])
        };
        let pos = pos2(x + 4. + step * (j as f32 + 0.5), bar.center().y);
        if font_picker && j > 0 {
            p.text(
                pos,
                Align2::CENTER_CENTER,
                *label,
                FontId::new(14., FontFamily::Name((*label).into())),
                ink,
            );
        } else {
            center(p, pos, label, 14., ink);
        }
    }
}

impl State {
    fn unit_settings(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, bottom: f32) {
        use units::Units;
        let p = &c.p;
        let t = tone();
        let mut fx = Motion::new(self, p);
        let mut prefs = locale::prefs();
        let u = &mut prefs.units;
        let width = (right - x) * 0.54;
        let start = x + width + 74.;
        fx.panel(0., vec2(0., 5.));
        let mut preset = match *u {
            _ if prefs.custom_active => 2,
            Units::METRIC => 0,
            Units::IMPERIAL => 1,
            _ => 2,
        };
        let previous = preset;
        choice_row(
            ui,
            p,
            pos2(x, 205.),
            width,
            "Presets",
            &["Metric", "Imperial", "Custom"],
            &mut preset,
        );
        if preset != previous {
            prefs.custom_active = preset == 2;
            *u = match preset {
                0 => Units::METRIC,
                1 => Units::IMPERIAL,
                _ => prefs.custom_units.unwrap_or(*u),
            };
        }
        let before_edit = *u;
        for (i, (label, choices, current)) in [
            ("Temperature", &units::TEMPERATURE[..], &mut u.temperature),
            ("Precipitation", &units::RAIN[..], &mut u.rain),
            ("Wind speed", &units::WIND[..], &mut u.wind),
            ("Solar energy", &units::SOLAR[..], &mut u.solar),
        ]
        .into_iter()
        .enumerate()
        {
            fx.item(30. + 35. * i as f32);
            choice_row(
                ui,
                p,
                pos2(x, 311. + i as f32 * (106. + interface::density() * 6.)),
                width,
                label,
                choices,
                current,
            );
        }
        if *u != before_edit {
            prefs.custom_active = true;
            prefs.custom_units = Some(*u);
        }
        fx.panel(60., vec2(6., 0.));
        p.vline(start - 37., 189. ..=bottom - 94., (1., t.grid));
        text(p, start, 205., "Preview", 17., t.ink);
        end(p, right, 205., "Sample data", 13., t.mute);
        preview(
            p,
            r(start, 238., right - start, 202.),
            c.art.mini(ui.ctx(), c.art.theme_id),
            t,
        );
        for (i, (label, value)) in [
            ("Total precipitation", u.format(1, 621.9)),
            ("Mean wind speed", u.format(2, 3.)),
            ("Mean solar energy", u.format(3, 3.2)),
            ("Freezing point", u.freezing()),
            ("Wet day threshold", u.wet_threshold()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 474. + i as f32 * 42. + if i >= 3 { 22. } else { 0. };
            preview_row(
                c,
                start,
                right,
                y,
                [15, 16, 17].get(i).copied(),
                label,
                value,
            );
        }
        p.hline(start..=right, 591., (1., t.grid));
        fx.panel(115., vec2(0., 3.));
        line(p, x, bottom - 43., right - x);
        text(
            p,
            x,
            bottom,
            "Applies to charts, summaries and CSV exports.",
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 284., bottom - 20., 284., 40.),
            Some(12),
            "Reset to metric",
            Kind::Normal,
        ) {
            *u = Units::METRIC;
            prefs.custom_active = false;
        }
        if prefs != locale::prefs() {
            self.atlas.pending_locale = Some(prefs);
            ui.ctx().request_repaint();
        }
    }
}

pub(crate) fn toggle_row(
    ui: &mut Ui,
    p: &Painter,
    x: f32,
    right: f32,
    y: f32,
    label: &str,
    value: &mut bool,
) {
    let t = tone();
    text(p, x, y, label, 17., t.ink);
    let res = hit(ui, r(x, y - 19., right - x, 38.));
    if res.clicked() {
        *value = !*value;
    }
    ThemeSwitch {
        track: r(right - 40., y - 11., 40., 22.),
        highlight: res.hovered() || res.has_focus(),
        position: if interface::options().reduced {
            if *value { 1. } else { 0. }
        } else {
            ui.ctx().animate_bool_with_time(
                Id::new(("map-switch", label)),
                *value,
                crate::interface::duration(0.16),
            )
        },
    }
    .paint(p, Vec2::ZERO);
}

fn percent_slider(
    ui: &mut Ui,
    p: &Painter,
    x: f32,
    right: f32,
    y: f32,
    value: &mut u16,
    label: &str,
) {
    let t = tone();
    let small = ui.max_rect().height() < 100.;
    let bar = r(
        x + 8.,
        y + if small { 30. } else { 42. },
        right - x - 16.,
        4.,
    );
    let res = ui
        .interact(
            bar.expand2(vec2(8., 15.)),
            Id::new(("percentage", label)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    hover_hint(ui, &res, "Double-click to reset to 100%");
    if res.double_clicked() {
        *value = 100;
    } else if (res.clicked() || res.dragged_by(PointerButton::Primary))
        && let Some(pt) = res.interact_pointer_pos()
    {
        *value = 50 + 10 * (15. * ((pt.x - bar.left()) / bar.width()).clamp(0., 1.)).round() as u16;
    }
    if ui.is_enabled() && res.has_focus() {
        for (key, delta) in [(Key::ArrowLeft, -10), (Key::ArrowRight, 10)] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                *value = (*value as i32 + delta).clamp(50, 200) as u16;
            }
        }
    }
    text(p, x, y, label, 17., t.ink);
    end(p, right, y, format!("{}%", *value), 15., t.tab);
    let knob = bar.left_center() + vec2(bar.width() * (*value - 50) as f32 / 150., 0.);
    p.rect_filled(bar, 2, t.grid);
    p.line_segment([bar.left_center(), knob], (4., t.tab));
    if res.hovered() || res.has_focus() {
        p.circle_filled(knob, 13., t.tab.gamma_multiply(0.14));
    }
    p.circle(knob, 8., t.tab, (1.5, t.surface));
    let labels = y + if small { 56. } else { 74. };
    text(p, x, labels, "50%", 13., t.mute);
    end(p, right, labels, "200%", 13., t.mute);
}

impl State {
    fn map_settings(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, bottom: f32) {
        let t = tone();
        let p = &c.p;
        let mut fx = Motion::new(self, p);
        let mut prefs = locale::prefs();
        let m = &mut prefs.map;
        let width = (right - x) * 0.54;
        let start = x + width + 74.;
        let edge = x + width;
        fx.panel(0., vec2(0., 5.));
        toggle_row(ui, p, x, edge, 214., "City labels", &mut m.labels);
        p.hline(x..=edge, 251., (1., t.grid));
        toggle_row(ui, p, x, edge, 288., "Regional borders", &mut m.borders);
        p.hline(x..=edge, 325., (1., t.grid));
        choice_row(
            ui,
            p,
            pos2(x, 368.),
            width,
            "Label language",
            &["Automatic", "English", "Українська"],
            &mut m.language,
        );
        percent_slider(ui, p, x, edge, 493., &mut m.sensitivity, "Zoom sensitivity");
        p.hline(x..=edge, 611., (1., t.grid));
        toggle_row(
            ui,
            p,
            x,
            edge,
            656.,
            "Remember map position",
            &mut m.remember,
        );
        if !m.remember {
            m.position = None;
            self.atlas.restore_view = None;
        }
        fx.panel(60., vec2(6., 0.));
        p.vline(start - 37., 189. ..=bottom - 94., (1., t.grid));
        text(p, start, 205., "Preview", 17., t.ink);
        let view = r(start, 238., right - start, 390.);
        map::preview(ui, c, view, *m, &mut self.atlas.preview);
        fx.panel(115., vec2(0., 3.));
        line(p, x, bottom - 43., right - x);
        text(
            p,
            x,
            bottom,
            "Changes apply to the Explore map.",
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 284., bottom - 20., 284., 40.),
            Some(12),
            "Reset defaults",
            Kind::Normal,
        ) {
            *m = Default::default();
            self.atlas.preview = None;
            ui.ctx().request_repaint();
        }
        if prefs != locale::prefs() {
            self.atlas.pending_locale = Some(prefs);
            ui.ctx().request_repaint();
        }
    }
}

impl State {
    fn interface_settings(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, height: f32) {
        let mut prefs = locale::prefs();
        let opts = &mut prefs.interface;
        let t = tone();
        let p = &c.p;
        let mut fx = Motion::new(self, p);
        let gap = 74.;
        let width = (right - x - gap) * 0.57;
        let start = x + width + gap;
        let footer = (height - FOOT - 51.).min(850.);
        let top = 205.;
        let end_y = footer - 76.;
        let room = end_y - top;
        let step = (room - 76.) / 4.;
        let edge = x + width;
        fx.panel(0., vec2(0., 5.));
        choice_row(
            ui,
            p,
            pos2(x, top),
            width,
            "Interface scale",
            &["90%", "100%", "110%", "125%", "150%"],
            &mut opts.scale,
        );
        let choices = font_choices();
        if opts.font >= choices.len() {
            opts.font = 0;
        }
        choice_row(
            ui,
            p,
            pos2(x, top + step),
            width,
            "Interface font",
            choices,
            &mut opts.font,
        );
        let speed_y = top + 2. * step;
        let mut slider = ui.new_child(UiBuilder::new().max_rect(r(x, speed_y - 16., width, 108.)));
        let mut pen = p.clone();
        if opts.reduced {
            slider.disable();
            pen.multiply_opacity(0.43);
        }
        percent_slider(
            &mut slider,
            &pen,
            x,
            edge,
            speed_y,
            &mut opts.speed,
            "Animation speed",
        );
        let toggle_y = end_y - 76. - step;
        toggle_row(ui, p, x, edge, toggle_y, "Reduce motion", &mut opts.reduced);
        text(
            p,
            x,
            toggle_y + 24.,
            "Minimize animations and visual transitions.",
            13.,
            t.mute,
        );
        let tip_y = toggle_y + step * 0.51;
        toggle_row(ui, p, x, edge, tip_y, "Show tooltips", &mut opts.tooltips);
        text(
            p,
            x,
            tip_y + 24.,
            "Button hints and climate terms. Chart values always appear.",
            13.,
            t.mute,
        );
        choice_row(
            ui,
            p,
            pos2(x, end_y - 76.),
            width,
            "Information density",
            &["Compact", "Standard", "Comfortable"],
            &mut opts.density,
        );
        fx.panel(45., vec2(6., 0.));
        p.vline(start - gap * 0.5, top - 14. ..=end_y, (1., t.grid));
        text(p, start, top, "Preview", 17., t.ink);
        let (label, w) = if right - start < 398. {
            ("Replay", 124.)
        } else {
            ("Replay animation", 196.)
        };
        let replay = c.button(
            ui,
            r(right - w, top - 17., w, 34.),
            Some(12),
            label,
            Kind::Normal,
        );
        let now = ui.input(|i| i.time);
        let id = Id::new("interface-replay");
        let since = ui.data_mut(|d| {
            let at = d.get_temp_mut_or_insert_with(id, || self.entered);
            if replay
                || *opts
                    != (interface::Options {
                        tooltips: opts.tooltips,
                        ..interface::options()
                    })
            {
                *at = now;
            }
            (*at).max(self.entered)
        });
        interface_preview(
            c,
            r(start, top + 35., right - start, room - 35.),
            *opts,
            (now - since) as f32,
        );
        fx.panel(100., vec2(0., 4.));
        line(p, x, footer - 43., right - x);
        text(
            p,
            x,
            footer,
            "Changes apply to the entire application.",
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 284., footer - 20., 284., 40.),
            Some(12),
            "Reset defaults",
            Kind::Normal,
        ) {
            *opts = Default::default();
        }
        if prefs != locale::prefs() {
            self.atlas.pending_locale = Some(prefs);
            ui.ctx().request_repaint();
        }
    }
}

fn interface_preview(c: &Canvas, b: Rect, opts: interface::Options, seconds: f32) {
    let t = tone();
    let u = units::current();
    let elapsed = seconds
        * if opts.reduced {
            1.
        } else {
            opts.speed as f32 / 100.
        };
    let phase = |delay: f32, duration: f32| {
        let f = if opts.reduced {
            elapsed / 0.085
        } else {
            (elapsed - delay) / duration
        }
        .clamp(0., 1.);
        if f < 1. {
            c.p.ctx().request_repaint();
        }
        1. - (1. - f).powi(3)
    };
    let strength = phase(0., 0.38);
    let b = b.translate(vec2(
        0.,
        if opts.reduced {
            0.
        } else {
            6. * (1. - strength)
        },
    ));
    let mut panel = c.p.with_clip_rect(b);
    panel.multiply_opacity(strength);
    panel.rect(
        b,
        10,
        t.paper.lerp_to_gamma(t.surface, 0.4),
        (1., t.grid),
        StrokeKind::Inside,
    );
    let dense = opts.density as f32 - 1.;
    let compact = b.height() < 452.;
    let pad = if compact { 12. } else { 22. };
    let x = b.left() + pad;
    let right = b.right() - pad;
    let width = right - x;
    let mut p = panel.clone();
    p.multiply_opacity(phase(0.06, 0.32));
    let y = b.top() + pad + 10.;
    text(
        &p,
        x,
        y,
        locale::city(0),
        if compact { 19. } else { 23. },
        t.ink,
    );
    c.preview_icon(&p, 3, pos2(right - 9., y), 18., t.ink);
    if !compact {
        text(
            &p,
            x,
            y + 26.,
            locale::coords(50.4501, 30.5234, 2),
            13.,
            t.mute,
        );
    }
    let field = r(
        x,
        y + if compact { 19. } else { 48. },
        width,
        if compact { 30. } else { 36. + dense * 4. },
    );
    p.rect(field, 7, t.surface, (1., t.edge), StrokeKind::Inside);
    c.preview_icon(&p, 13, field.left_center() + vec2(17., 0.), 15., t.mute);
    text(
        &p,
        x + 34.,
        field.center().y,
        date_range(Selection::default()),
        13.,
        t.ink,
    );
    let chevron = field.right_center() - vec2(16., 0.);
    p.add(Shape::line(
        vec![
            chevron - vec2(4., 2.),
            chevron + vec2(0., 2.),
            chevron + vec2(4., -2.),
        ],
        (1.4, t.mute),
    ));
    let y = field.bottom() + if compact { 18. } else { 28. };
    text(&p, x, y, "Mean temperature", 14., t.ink);
    let top = if compact {
        end(&p, right, y, u.format(0, 9.3), 18., t.ink);
        y + 17.
    } else {
        text(&p, x, y + 33., u.format(0, 9.3), 29., t.ink);
        y + 60.
    };
    let h = if compact {
        30. + dense * 3.
    } else {
        38. + dense * 5.
    };
    let row = if compact {
        23. + dense * 2.
    } else {
        32. + dense * 4.
    };
    let count = if b.height() < 330. { 1 } else { 2 };
    let buttons = b.bottom() - pad - h - (count - 1) as f32 * (h + 7.);
    let stats = buttons - row * 3. - 5.;
    let chart = r(x, top, width, (stats - top - 9.).max(12.));
    for n in 0..4 {
        p.hline(
            chart.x_range(),
            chart.top() + chart.height() * n as f32 / 3.,
            (1., t.grid),
        );
    }
    let trace = phase(0.12, 0.79);
    let mut clip = chart.expand(4.);
    clip.max.x = chart.left() + width * trace + 3.;
    let pen = panel.with_clip_rect(clip);
    let mut last = None;
    for (i, v) in [
        -0.1, -5., 5.6, 9.7, 13.2, 18.6, 22.5, 19.6, 16., 8., 4.6, -1.,
    ]
    .into_iter()
    .enumerate()
    {
        let at = pos2(
            x + width * i as f32 / 11.,
            chart.bottom() - (v + 6.) / 30. * chart.height(),
        );
        if let Some(prev) = last {
            pen.line_segment([prev, at], (2., t.a));
        }
        pen.circle_filled(at, 2.7, t.a);
        last = Some(at);
    }
    for (i, (name, v)) in [
        ("Total precipitation", 621.9),
        ("Mean wind speed", 3.),
        ("Mean solar energy", 3.2),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = panel.clone();
        p.multiply_opacity(phase(0.28 + i as f32 * 0.065, 0.36));
        let y = stats + row * (i as f32 + 0.5);
        c.preview_icon(&p, 15 + i, pos2(x + 7., y), 15., t.mute);
        text(&p, x + 22., y, name, 13., t.mute);
        end(&p, right, y, u.format(i + 1, v), 13., t.ink);
    }
    for (i, label) in ["Compare locations", "View climate trends"]
        .into_iter()
        .take(count)
        .enumerate()
    {
        let mut p = panel.clone();
        p.multiply_opacity(phase(0.45 + i as f32 * 0.055, 0.32));
        let rect = r(x, buttons + (h + 7.) * i as f32, width, h);
        let ink = if i == 0 { t.btntext } else { t.ink };
        p.rect(
            rect,
            7,
            if i == 0 { t.button } else { t.surface },
            (1., if i == 0 { t.button } else { t.edge }),
            StrokeKind::Inside,
        );
        let w = p
            .layout_no_wrap(tr(label).to_owned(), font(13.), ink)
            .size()
            .x;
        c.preview_icon(&p, i + 1, rect.center() - vec2(w * 0.5 + 5., 0.), 16., ink);
        center(&p, rect.center() + vec2(12., 0.), label, 13., ink);
    }
}
