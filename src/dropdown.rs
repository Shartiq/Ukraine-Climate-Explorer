//! The panel is drawn on its own layer, outside the animated page and its clips.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Field,
    Search,
    Streets,
    Marker,
    Compare,
    Custom,
    Select,
}

#[derive(Default)]
pub(super) struct Picker {
    fields: Vec<(Menu, Source, Rect)>,
    pub origin: Option<Source>,
    shown: Option<(Menu, Rect)>,
    began: f64,
    closing: Option<(f64, f32)>,
    outgoing: Option<(f64, Menu, Vec<epaint::ClippedShape>)>,
    range: RangePicker,
}
impl Picker {
    pub fn begin(&mut self) {
        self.fields.clear();
    }
    // Register the live geometry on every frame, including after an F11 resize.
    pub fn anchor(&mut self, menu: Menu, source: Source, b: Rect) -> Rect {
        self.fields.push((menu, source, b));
        b
    }
    pub fn field(
        &mut self,
        ui: &mut Ui,
        c: &Canvas,
        b: Rect,
        menu: Menu,
        icon: usize,
        value: &str,
    ) -> bool {
        self.anchor(menu, Source::Field, b);
        let open = self.shown == Some((menu, b)) && self.closing.is_none();
        let res = hit(ui, b);
        let p = &c.p;
        let (shape, ink) = control(p, b, &res, Kind::Normal, open);
        p.add(shape);
        let margin = if menu == Menu::Mode { 15. } else { 21. };
        c.icon(icon, b.left_center() + vec2(margin, 0.), 17., ink);
        chevron(p, &res, b, open);
        let label = if b.width() < 140. {
            data::short_name(value)
        } else {
            value
        };
        let mut size = 13.;
        let space = b.width() - margin - 37.;
        while size > 10.
            && p.layout_no_wrap(label.to_owned(), font(size), tone().ink)
                .size()
                .x
                > space
        {
            size -= 0.5;
        }
        text(
            p,
            b.left() + margin + 14.,
            b.center().y,
            address::fit(p, label, size, space),
            size,
            tone().ink,
        );
        res.clicked()
    }
}

fn place(screen: Rect, anchor: Rect, size: Vec2) -> Rect {
    let bounds = screen.shrink(12.);
    let size = size.min(bounds.size());
    let below = anchor.bottom() + 6.;
    let above = anchor.top() - 6. - size.y;
    let y = if below + size.y <= bounds.bottom() || above < bounds.top() {
        below
    } else {
        above
    };
    let x = if anchor.left() + size.x <= bounds.right() {
        anchor.left()
    } else {
        anchor.right() - size.x
    };
    Rect::from_min_size(pos2(x, y).clamp(bounds.min, bounds.max - size), size)
}

impl State {
    pub fn open_at(&mut self, menu: Menu, anchor: Source) {
        self.menu = Some(menu);
        self.picker.origin = Some(anchor);
    }
    fn picker_size(&self, menu: Menu, anchor: Rect) -> Vec2 {
        match menu {
            Menu::Mode => vec2(
                anchor.width().max(187.),
                16. + 40.
                    * if self.query.comparison.is_some() {
                        4.
                    } else {
                        3.
                    },
            ),
            Menu::Metric => vec2(anchor.width(), 176.),
            Menu::Aggregation => vec2(anchor.width().max(178.), 176.),
            Menu::Season => vec2(170., 216.),
            Menu::City | Menu::TrendCity | Menu::Compare => vec2(anchor.width().max(398.), 416.),
            Menu::Period => vec2(anchor.width().max(310.), 372.),
            Menu::Years | Menu::Baseline => vec2(anchor.width().max(276.), 318.),
        }
    }

    pub fn dropdown(&mut self, ctx: &Context, canvas: &Canvas) {
        let now = ctx.input(|i| i.time);
        // Replay only paint commands during dismissal: no focus, input, or
        // disabled-state tint. Switching fields can now fade both menus at once.
        if let Some((start, menu, shapes)) = &self.picker.outgoing {
            let alpha =
                (1. - ((now - *start) as f32 / interface::duration(0.16)).clamp(0., 1.)).powi(2);
            if alpha <= 0.001 || self.menu == Some(*menu) {
                self.picker.outgoing = None;
            } else {
                let mut painter =
                    ctx.layer_painter(LayerId::new(Order::Middle, Id::new("picker-exit")));
                painter.set_opacity(alpha);
                for shape in shapes {
                    painter
                        .with_clip_rect(shape.clip_rect)
                        .add(shape.shape.clone());
                }
                ctx.request_repaint();
            }
        }
        if self.message.is_some() {
            self.menu = None;
            self.picker.origin = None;
        }
        // Foreground panels use screen coordinates, fields use page coordinates.
        let offset = interface::origin(ctx);
        let mut screen = ctx.screen_rect();
        screen.min += window::offset(ctx);
        if let Some(menu) = self.menu {
            let source = self.picker.origin.unwrap_or(Source::Field);
            let anchor = self
                .picker
                .fields
                .iter()
                .find(|(m, s, _)| *m == menu && *s == source)
                .or_else(|| self.picker.fields.iter().find(|(m, _, _)| *m == menu))
                .map_or_else(|| r(166., 32., 254., 40.), |entry| entry.2);
            if self.picker.shown.map(|v| v.0) != Some(menu) || self.picker.closing.is_some() {
                self.city_search.clear();
                self.addresses.clear();
                self.picker.range = RangePicker::new(self, menu);
                // Reverse a closing panel at its current opacity.
                let resume = self
                    .picker
                    .closing
                    .filter(|_| self.picker.shown == Some((menu, anchor)))
                    .map_or(0., |(start, at)| {
                        at * (1. - ((now - start) as f32 / interface::duration(0.16)).clamp(0., 1.))
                            .powi(2)
                    });
                self.picker.began =
                    now - interface::duration(0.28) as f64 * (1. - (1. - resume as f64).cbrt());
                self.picker.closing = None;
            }
            self.picker.shown = Some((menu, anchor));
        }
        let Some((menu, anchor)) = self.picker.shown else {
            return;
        };
        let panel = place(
            screen,
            anchor.translate(offset),
            self.picker_size(menu, anchor),
        );
        let elapsed = (now - self.picker.began) as f32;
        let mut amount = 1. - (1. - (elapsed / interface::duration(0.28)).clamp(0., 1.)).powi(3);
        if self.menu.is_none() {
            let (start, at) = *self.picker.closing.get_or_insert((now, amount));
            amount = at
                * (1. - ((now - start) as f32 / interface::duration(0.16)).clamp(0., 1.)).powi(2);
            if amount <= 0.001 {
                self.picker.shown = None;
                self.picker.origin = None;
                self.city_search.clear();
                self.addresses.clear();
                return;
            }
        }
        if amount < 1. || self.menu.is_none() {
            ctx.request_repaint();
        }
        let upward = panel.bottom() <= anchor.top() + offset.y;
        let mut visible = panel;
        let height = panel.height() * (1. - interface::travel(0.35) * (1. - amount));
        if upward {
            visible.min.y = panel.bottom() - height;
        } else {
            visible.max.y = panel.top() + height;
        }
        let id = Id::new(("dropdown", menu));
        let closing = self.menu.is_none();
        // Intercept outside clicks without greying out every widget on the page.
        if !closing {
            Area::new(Id::new("picker-shield"))
                .order(Order::Middle)
                .fixed_pos(screen.min)
                .default_size(screen.size())
                .movable(false)
                .constrain(false)
                .sense(Sense::click_and_drag())
                .show(ctx, |ui| ui.set_min_size(screen.size()));
        }
        canvas.p.rect_filled(
            screen.translate(-offset),
            0,
            Color32::from_black_alpha((34. * amount) as u8),
        );
        if closing && self.picker.outgoing.is_some() {
            return;
        }
        let mut done = false;
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .default_size(panel.size())
            .constrain(false)
            .movable(false)
            .interactable(!closing)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_min_size(panel.size());
                if closing {
                    ui.disable();
                }
                ui.set_opacity(amount);
                let c = Canvas {
                    p: ui.painter().with_clip_rect(screen),
                    art: canvas.art,
                    uv: canvas.uv,
                    street_blur: canvas.street_blur,
                };
                c.dropdown_glass(visible);
                let pad = if matches!(
                    menu,
                    Menu::Mode | Menu::Metric | Menu::Aggregation | Menu::Season
                ) {
                    8.
                } else {
                    12.
                };
                let inner = panel.shrink(pad);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::Min)),
                );
                child.set_clip_rect(visible.shrink(4.));
                let ui = &mut child;
                let c = Canvas {
                    p: ui.painter().clone(),
                    ..c
                };
                done = match menu {
                    Menu::City | Menu::Compare | Menu::TrendCity => self.address_picker(ui, menu),
                    Menu::Metric | Menu::Mode | Menu::Season | Menu::Aggregation => {
                        self.options(ui, &c, menu, inner, elapsed, upward)
                    }
                    Menu::Period | Menu::Years | Menu::Baseline => {
                        if self.picker.range.show(ui, &c, inner, menu == Menu::Period) {
                            let dates = self.picker.range.dates;
                            let years = dates.map(|d| d.year());
                            match menu {
                                Menu::Period => [self.query.start, self.query.end] = dates,
                                Menu::Years => {
                                    self.trends.years = years;
                                    self.trends.zoom = Default::default();
                                }
                                _ => self.trends.base = years,
                            }
                            true
                        } else {
                            false
                        }
                    }
                };
            });
        if closing {
            return;
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let outside = ctx.input(|i| {
            i.pointer
                .interact_pos()
                .filter(|pt| i.pointer.any_click() && !panel.contains(*pt))
                .map(|pt| pt - offset)
        });
        if done || escape || (elapsed > 0. && outside.is_some()) {
            self.menu = None;
            self.picker.origin = None;
            self.picker.closing = Some((now, amount));
            let layer = LayerId::new(Order::Foreground, id);
            self.picker.outgoing = ctx.graphics(|g| {
                g.get(layer)
                    .map(|list| (now, menu, list.all_entries().cloned().collect()))
            });
            if !done
                && !escape
                && let Some(pt) = outside
                && let Some(&(next, source, b)) =
                    self.picker.fields.iter().find(|(_, _, b)| b.contains(pt))
                && b != anchor
            {
                self.open_at(next, source);
            }
            ctx.request_repaint();
        }
    }
    fn options(
        &mut self,
        ui: &mut Ui,
        c: &Canvas,
        menu: Menu,
        b: Rect,
        elapsed: f32,
        upward: bool,
    ) -> bool {
        let modes = [Mode::Daily, Mode::Weekly, Mode::Monthly, Mode::Difference];
        let labels: &[&str] = match menu {
            Menu::Aggregation => &["Daily", "Monthly", "Seasonal", "Yearly"],
            Menu::Season => &["Annual", "Winter", "Spring", "Summer", "Autumn"],
            Menu::Metric => &METRICS,
            _ if self.query.comparison.is_none() => &["Daily", "Weekly", "Monthly"],
            _ => &["Daily", "Weekly", "Monthly", "Difference"],
        };
        let count = labels.len();
        let mut chosen = false;
        for i in 0..count {
            let selected = if menu == Menu::Season {
                self.trends.season == i
            } else if menu == Menu::Aggregation {
                self.aggregation == i
            } else if menu == Menu::Metric {
                self.trends.metric == i
            } else {
                self.chart.mode == modes[i]
            };
            let rect = r(b.left(), b.top() + 40. * i as f32, b.width(), 38.);
            let response = hit(ui, rect);
            let order = if upward { count - 1 - i } else { i };
            let progress = if interface::options().reduced {
                1.
            } else {
                ((elapsed * interface::speed() - 0.028 * order as f32) / 0.20).clamp(0., 1.)
            };
            let mut p = c.p.clone();
            p.multiply_opacity(progress);
            let dy = (1. - progress).powi(2) * if upward { 6. } else { -6. };
            let rect = rect.translate(vec2(0., dy));
            let ink = highlight(&p, rect, &response, selected);
            let mut x = rect.left() + 12.;
            if menu == Menu::Metric {
                let icon = Canvas { p: p.clone(), ..*c };
                icon.icon(14 + i, pos2(x + 9., rect.center().y), 18., ink);
                x += 27.;
            }
            text(&p, x, rect.center().y, labels[i], 13., ink);
            if response.clicked() {
                if menu == Menu::Season {
                    self.trends.season = i;
                    self.trends.zoom = Default::default();
                } else if menu == Menu::Aggregation {
                    self.aggregation = i;
                    self.analyze_zoom = Default::default();
                } else if menu == Menu::Metric {
                    self.trends.metric = i;
                } else {
                    self.chart.mode = modes[i];
                    self.chart.reset(self.query.comparison.is_some());
                }
                chosen = true;
            }
        }
        chosen
    }
}

pub(super) fn highlight(p: &Painter, b: Rect, res: &Response, selected: bool) -> Color32 {
    let (shape, ink) = control(
        p,
        b,
        res,
        if selected { Kind::Active } else { Kind::Plain },
        false,
    );
    p.add(shape);
    if selected {
        let mid = b.right_center() - vec2(18., 0.);
        p.add(Shape::line(
            vec![
                mid + vec2(-5., 0.),
                mid + vec2(-1., 4.),
                mid + vec2(6., -4.),
            ],
            (1.8, tone().tab),
        ));
    }
    ink
}

#[derive(Default)]
struct RangePicker {
    dates: [NaiveDate; 2],
    side: usize,
    cursor: NaiveDate,
    years: bool,
}
impl RangePicker {
    fn new(state: &State, menu: Menu) -> Self {
        let dates = match menu {
            Menu::Years => state
                .trends
                .years
                .map(|year| NaiveDate::from_ymd_opt(year, 1, 1).unwrap()),
            Menu::Baseline => state
                .trends
                .base
                .map(|year| NaiveDate::from_ymd_opt(year, 1, 1).unwrap()),
            _ => [state.query.start, state.query.end],
        };
        Self {
            dates,
            side: 0,
            cursor: dates[0].with_day(1).unwrap(),
            years: menu != Menu::Period,
        }
    }
    fn focus(&mut self, side: usize) {
        self.side = side;
        self.cursor = self.dates[side].with_day(1).unwrap();
    }
    fn select(&mut self, d: NaiveDate) {
        self.dates[self.side] = d;
        if self.dates[0] > self.dates[1] {
            self.dates[1 - self.side] = d;
        }
        if self.side == 0 {
            self.focus(1);
        }
    }
    fn show(&mut self, ui: &mut Ui, c: &Canvas, b: Rect, calendar: bool) -> bool {
        let p = &c.p;
        let w = (b.width() - 8.) / 2.;
        for (i, label) in ["From", "To"].iter().enumerate() {
            let x = b.left() + (w + 8.) * i as f32;
            text(p, x + 4., b.top() + 9., label, 12., tone().mute);
            let date = if calendar {
                locale::date(self.dates[i])
            } else {
                self.dates[i].year().to_string()
            };
            if c.button(
                ui,
                r(x, b.top() + 23., w, 35.),
                Some(13),
                &date,
                if self.side == i {
                    Kind::Active
                } else {
                    Kind::Normal
                },
            ) {
                self.focus(i);
                self.years = !calendar;
            }
        }
        let y = b.top() + 84.;
        let last = chrono::Local::now().year();
        let start = (self.cursor.year() - 1981).div_euclid(12) * 12 + 1981;
        let title = if self.years {
            format!("{} – {}", start, start + 11)
        } else {
            locale::month_title(self.cursor)
        };
        let header = r(b.left() + 36., y - 16., b.width() - 72., 32.);
        if calendar {
            if c.button(ui, header, None, &title, Kind::Plain) {
                self.years = !self.years;
            }
        } else {
            center(p, header.center(), title, 14., tone().ink);
        }
        for (back, x) in [(true, b.left()), (false, b.right() - 32.)] {
            let delta = if self.years { 12 * 12 } else { 1 };
            let (label, next) = if back {
                (
                    "‹",
                    self.cursor.checked_sub_months(chrono::Months::new(delta)),
                )
            } else {
                (
                    "›",
                    self.cursor.checked_add_months(chrono::Months::new(delta)),
                )
            };
            let enabled = if self.years {
                if back {
                    start > 1981
                } else {
                    start + 12 <= last
                }
            } else {
                next.is_some_and(|d| (1981..=last).contains(&d.year()))
            };
            let rect = r(x, y - 16., 32., 32.);
            if enabled {
                if c.button(ui, rect, None, label, Kind::Normal)
                    && let Some(d) = next
                {
                    self.cursor = d.with_year(d.year().clamp(1981, last)).unwrap();
                }
            } else {
                center(p, rect.center(), label, 16., tone().soft);
            }
        }
        // Fade in each new month or decade without moving its hit targets.
        let id = ui.make_persistent_id("range-page");
        let key = (self.years, self.cursor);
        let now = p.ctx().input(|i| i.time);
        let elapsed = ui.data_mut(|d| {
            let state = d.get_temp_mut_or_insert_with(id, || (key, 0.0_f64));
            if state.0 != key {
                *state = (key, now);
            }
            (now - state.1) as f32
        });
        let opacity = ui.opacity();
        if elapsed < interface::duration(0.19) {
            ui.ctx().request_repaint();
            ui.multiply_opacity(0.22 + 0.78 * (elapsed / interface::duration(0.19)).clamp(0., 1.));
        }
        if self.years {
            let w = b.width() / 4.;
            for i in 0..12 {
                let year = start + i;
                let cell = r(
                    b.left() + (i % 4) as f32 * w,
                    b.top() + 110. + (i / 4) as f32 * 44.,
                    w,
                    42.,
                )
                .shrink(1.);
                let in_range =
                    !calendar && (self.dates[0].year()..=self.dates[1].year()).contains(&year);
                if cell_button(
                    ui,
                    cell,
                    year,
                    self.dates[self.side].year() == year,
                    in_range,
                    (1981..=last).contains(&year),
                ) {
                    if calendar {
                        self.cursor = self.cursor.with_year(year).unwrap();
                        self.years = false;
                    } else {
                        self.select(NaiveDate::from_ymd_opt(year, 1, 1).unwrap());
                    }
                }
            }
        } else {
            let w = b.width() / 7.;
            let mut weekdays = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
            if locale::prefs().sunday {
                weekdays.rotate_right(1);
            }
            for (i, label) in weekdays.iter().enumerate() {
                center(
                    ui.painter(),
                    pos2(b.left() + w * (i as f32 + 0.5), b.top() + 117.),
                    label,
                    11.,
                    tone().soft,
                );
            }
            let first = self.cursor;
            let offset = if locale::prefs().sunday {
                first.weekday().num_days_from_sunday()
            } else {
                first.weekday().num_days_from_monday()
            };
            for day in 1..=31 {
                let Some(date) = first.with_day(day) else {
                    break;
                };
                let i = day - 1 + offset;
                let cell = r(
                    b.left() + (i % 7) as f32 * w,
                    b.top() + 131. + (i / 7) as f32 * 28.,
                    w,
                    28.,
                )
                .shrink(1.);
                if cell_button(
                    ui,
                    cell,
                    day as i32,
                    self.dates.contains(&date),
                    (self.dates[0]..=self.dates[1]).contains(&date),
                    true,
                ) {
                    self.select(date);
                }
            }
        }
        ui.set_opacity(opacity);
        c.button(
            ui,
            r(b.left(), b.bottom() - 36., b.width(), 36.),
            None,
            "Apply",
            Kind::Gold,
        )
    }
}

fn cell_button(
    ui: &mut Ui,
    cell: Rect,
    value: i32,
    selected: bool,
    in_range: bool,
    enabled: bool,
) -> bool {
    if !enabled {
        center(
            ui.painter(),
            cell.center(),
            value,
            12.,
            tone().soft.gamma_multiply(0.5),
        );
        return false;
    }
    let res = hit(ui, cell);
    let p = ui.painter();
    let hover = ui.ctx().animate_bool_with_time(
        res.id.with("cell"),
        res.hovered(),
        crate::interface::duration(0.14),
    );
    let ink = if selected { tone().a } else { tone().ink };
    let alpha = if selected {
        0.16
    } else if in_range {
        0.06
    } else {
        0.
    };
    p.rect(
        cell,
        7,
        tone().a.gamma_multiply(alpha + 0.1 * hover),
        (
            1.,
            tone()
                .a
                .gamma_multiply(if selected { 0.58 } else { 0.32 * hover }),
        ),
        StrokeKind::Inside,
    );
    center(p, cell.center(), value, 12., ink);
    res.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_keeps_panels_within_the_screen() {
        for size in [vec2(1440., 900.), vec2(1634., 900.), vec2(1440., 1012.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            for anchor in [
                r(432.5, 73., 254.5, 40.),
                r(size.x - 184., 211., 127., 40.),
                r(32., size.y - 72., 140., 40.),
            ] {
                for dims in [vec2(398., 416.), vec2(310., 372.), vec2(276., 318.)] {
                    let b = place(screen, anchor, dims);
                    assert!(screen.shrink(11.).contains_rect(b));
                    assert!(b.top() == anchor.bottom() + 6. || b.bottom() == anchor.top() - 6.);
                    assert!(b.x_range().contains(anchor.center().x));
                }
            }
        }
    }

    struct TestApp {
        app: Explorer,
        ctx: Context,
        time: f64,
    }
    impl TestApp {
        fn new(page: Page) -> Self {
            let ctx = Context::default();
            fonts(&ctx);
            let mut app = Explorer {
                art: Art::new(&ctx),
                state: State::new(),
            };
            app.state.page = page;
            let mut test = Self { app, ctx, time: 0. };
            test.frame(vec![]);
            test.wait();
            test
        }
        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.016;
            let input = RawInput {
                time: Some(self.time),
                screen_rect: Some(r(0., 0., 1440., 900.)),
                events,
                ..Default::default()
            };
            let _ = self.ctx.run(window::windowed(&self.ctx, input), |ctx| {
                self.app.frame(ctx)
            });
        }
        fn wait(&mut self) {
            self.time += 0.5;
            self.frame(vec![]);
            self.frame(vec![]);
        }
        fn click(&mut self, x: f32, y: f32) {
            let pos = pos2(x, y);
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(vec![]);
            self.wait();
        }
        fn escape(&mut self) {
            self.frame(vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            self.wait();
        }
        fn check(&self, menu: Menu, x: f32, y: f32) {
            let s = &self.app.state;
            assert_eq!(s.menu, Some(menu));
            let (visible, b) = s.picker.shown.unwrap();
            assert_eq!(visible, menu);
            let pos = place(self.ctx.screen_rect(), b, s.picker_size(menu, b)).min;
            assert!(pos.distance(pos2(x, y)) < 1., "{menu:?} {pos:?}");
        }
    }

    #[test]
    fn trends_fields_switch_apply_and_dismiss() {
        let mut test = TestApp::new(Page::Trends);
        test.click(535., 92.);
        test.check(Menu::Metric, 432.5, 119.);
        test.click(490., 225.);
        assert_eq!(test.app.state.trends.metric, 2);
        assert_eq!(test.app.state.menu, None);
        test.click(235., 95.);
        test.check(Menu::TrendCity, 166., 119.);
        test.click(510., 92.);
        test.check(Menu::Metric, 432.5, 119.);
        test.click(510., 92.);
        assert_eq!(test.app.state.menu, None);
        test.click(840., 90.);
        test.check(Menu::Years, 699., 119.);
        test.click(738., 310.);
        assert_eq!(test.app.state.trends.years, [1996, 2025]);
        test.escape();
        assert_eq!(test.app.state.menu, None);
        test.click(840., 90.);
        test.click(738., 310.);
        test.click(810., 407.);
        assert_eq!(test.app.state.trends.years, [1997, 2025]);
        test.click(1060., 95.);
        test.check(Menu::Baseline, 965.5, 119.);
        test.click(79., 165.);
        assert!(test.app.state.page == Page::Trends);
        assert_eq!(test.app.state.menu, None);
        test.click(689., 144.);
        test.check(Menu::Years, 614.375, 167.);
    }
    #[test]
    fn map_pickers_capture_clicks_and_close_without_selecting_a_point() {
        let mut test = TestApp::new(Page::Explore);
        test.click(450., 55.);
        test.check(Menu::City, 390., 78.);
        test.click(510., 255.);
        assert!(matches!(
            test.app.state.query.primary,
            Some(Location::City(_))
        ));
        test.click(1100., 230.);
        test.check(Menu::City, 802., 257.);
        test.click(1300., 230.);
        test.check(Menu::Compare, 985., 257.);
        test.click(700., 320.);
        assert_eq!(test.app.state.menu, None);
        assert!(!test.app.state.query.primary.is_some_and(Location::custom));
        test.click(1100., 305.);
        test.check(Menu::Period, 1073., 331.);
        test.click(1228., 487.);
        assert_eq!(test.app.state.query.start.day(), 1);
        test.click(1210., 674.);
        assert_eq!(test.app.state.query.start.day(), 2);
        test.click(135., 558.);
        test.check(Menu::Mode, 38., 580.);
        test.click(119., 649.);
        assert!(test.app.state.chart.mode == Mode::Weekly);
        assert_eq!(test.app.state.menu, None);
        test.click(785., 830.);
        test.check(Menu::Compare, 715., 389.);
        test.click(785., 830.);
        assert!(test.app.state.menu.is_none());
        test.click(79., 252.);
        assert!(test.app.state.page == Page::Analyze);
        test.click(208., 120.);
        test.check(Menu::City, 174., 153.);
        test.click(409., 120.);
        test.check(Menu::Compare, 357., 153.);
        test.click(740., 540.);
        test.click(275., 201.);
        test.check(Menu::Period, 174., 227.);
    }
}
