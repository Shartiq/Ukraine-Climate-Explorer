use super::*;
pub fn pin(p: &Painter, pt: Pos2) {
    p.circle(
        pt,
        23.,
        tone().a.gamma_multiply(0.11),
        (2., tone().a.gamma_multiply(0.45)),
    );
    p.circle(pt, 14., tone().surface, (3., tone().a));
    p.circle_filled(pt, 5., tone().a);
}
fn value(v: Option<f64>, unit: &str) -> String {
    v.map_or("—".into(), |v| format!("{v:.1} {unit}"))
}
impl State {
    pub fn select_city(&mut self, i: Location) {
        self.query_select(i);
        self.camera.focus(i, self.compact);
    }
    pub fn query_select(&mut self, i: Location) {
        if self.query.comparison == Some(i) {
            self.query.comparison = self.query.primary;
        }
        if self.trends.city.is_none()
            || self.trends.city == self.query.primary
            || i.custom()
            || self.trends.city.is_some_and(Location::custom)
        {
            self.trends.city = Some(i);
            self.trends.zoom = Default::default();
        }
        self.query.primary = Some(i);
        self.location = true;
    }
    pub fn explore(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let (dx, dy) = extra(ui);
        let mut fx = Motion::new(self, p);
        fx.panel(15., vec2(0., -10.));
        c.glass(r(1074. + dx, 32., 280., 80.));
        c.icon(14, pos2(1094. + dx, 53.), 14., tone().ink);
        text(
            p,
            1107. + dx,
            53.,
            if self.query.primary.is_some_and(Location::custom) {
                "Air temp, °C"
            } else {
                "Air temperature, °C"
            },
            12.,
            tone().mute,
        );
        fx.item(95.);
        let mut mesh = Mesh::default();
        for (i, (a, b, d)) in [
            (76, 95, 224),
            (79, 155, 234),
            (127, 208, 227),
            (159, 221, 160),
            (240, 207, 92),
            (242, 138, 62),
            (224, 70, 78),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 1087. + dx + i as f32 * 42.33;
            for y in [69., 77.] {
                mesh.colored_vertex(pos2(x, y), Color32::from_rgb(a, b, d));
            }
            if i > 0 {
                let j = i as u32 * 2;
                mesh.add_triangle(j - 2, j - 1, j);
                mesh.add_triangle(j, j - 1, j + 1);
            }
            center(
                p,
                pos2(1097. + dx + i as f32 * 39., 92.),
                ["−20", "−10", "0", "+10", "+20", "+30", "+40"][i],
                11.,
                tone().soft,
            );
        }
        p.add(mesh);
        if let Some(primary) = self.query.primary
            && let Some(stats) = self.current().and_then(|r| r.cities[0].stats.as_ref())
        {
            let marker = 1087. + dx + ((stats.avg as f32 + 20.) / 60.).clamp(0., 1.) * 254.;
            p.circle(pos2(marker, 73.), 5., tone().surface, (2., tone().ink));
            right(
                p,
                1341. + dx,
                53.,
                format!(
                    "{}  {:.1}°",
                    address::fit(
                        p,
                        data::short_name(&self.addresses.label(primary)),
                        11.,
                        85.
                    ),
                    stats.avg
                ),
                tone().ink,
            );
        }
        fx.finish_item();
        c.glass(r(1366. + dx, 32., 42., 80.));
        line(p, 1375. + dx, 72., 24.);
        fx.panel(0., vec2(0., -8.));
        self.map_controls(ui, c);
        fx.refresh("point-card", (self.query.primary, self.location));
        fx.result(95., vec2(0., 18.));
        if let Some(primary) = self.query.primary {
            if self.location {
                let (x, y) = if self.compact {
                    (32., 654. + dy)
                } else {
                    (552. + dx * 0.5, 654. + dy)
                };
                c.glass(r(x, y, 320., 214.));
                fx.item(45.);
                let (_, lat, lon) = primary.info();
                let name = self.addresses.name(primary);
                if c.button(
                    ui,
                    self.picker
                        .anchor(Menu::City, Source::Marker, r(x + 17., y + 17., 36., 36.)),
                    Some(10),
                    "",
                    Kind::Active,
                ) {
                    self.open_at(Menu::City, Source::Marker)
                }
                if primary.custom() {
                    let (street, town) = name.split_once(", ").unwrap_or((&name, ""));
                    text(
                        p,
                        x + 65.,
                        y + 20.,
                        address::fit(p, street, 15., 202.),
                        15.,
                        tone().ink,
                    );
                    text(
                        p,
                        x + 65.,
                        y + 39.,
                        address::fit(p, town, 12., 202.),
                        12.,
                        tone().mute,
                    );
                    if ui.rect_contains_pointer(r(x + 62., y + 7., 208., 60.)) {
                        egui_tooltip(ui, &name);
                    }
                } else {
                    text(
                        p,
                        x + 65.,
                        y + 29.,
                        &name,
                        if name.len() > 16 { 16. } else { 20. },
                        tone().ink,
                    );
                }
                mono(
                    p,
                    x + 65.,
                    y + 58.,
                    format!("{lat:.6}° N, {lon:.6}° E"),
                    tone().soft,
                );
                if c.button(ui, r(x + 271., y + 17., 32., 32.), Some(8), "", Kind::Plain) {
                    self.location = false
                }
                let city = self.current().map(|r| &r.cities[0]);
                for (i, (label, unit)) in [("Avg temp", "°C"), ("Precip", "mm"), ("Wind", "m/s")]
                    .into_iter()
                    .enumerate()
                {
                    fx.item(95. + i as f32 * 48.);
                    let a = x + 17. + 98. * i as f32;
                    p.rect_filled(r(a, y + 79., 90., 62.), 10, white(15));
                    text(p, a + 11., y + 96., label, 12., tone().mute);
                    let v = city.and_then(|c| {
                        let s = c.series(i);
                        if i == 1 {
                            mean(s).map(|_| s.iter().filter_map(|v| v.1).sum())
                        } else {
                            mean(s)
                        }
                    });
                    let s = if i == 1 {
                        v.map_or("—".into(), |v| format!("{v:.0}"))
                    } else {
                        value(v, "").trim().to_owned()
                    };
                    let rect = p.text(
                        pos2(a + 11., y + 120.),
                        Align2::LEFT_CENTER,
                        &s,
                        font(if s.len() > 4 { 16. } else { 20. }),
                        tone().ink,
                    );
                    text(p, rect.right() + 2., y + 123., unit, 11., tone().mute);
                }
                fx.item(220.);
                if c.button(
                    ui,
                    r(x + 17., y + 157., 138., 40.),
                    Some(23),
                    "Show charts",
                    Kind::Gold,
                ) {
                    self.page = Page::Analyze;
                    if self.current().is_none() {
                        self.load(ui.ctx(), false);
                    }
                }
                fx.item(260.);
                if c.button(
                    ui,
                    self.picker.anchor(
                        Menu::Compare,
                        Source::Compare,
                        r(x + 163., y + 157., 140., 40.),
                    ),
                    Some(1),
                    "Compare",
                    Kind::Normal,
                ) {
                    self.open_at(Menu::Compare, Source::Compare)
                }
            } else if c.button(
                ui,
                r(
                    if self.compact { 32. } else { 552. + dx * 0.5 },
                    828. + dy,
                    190.,
                    40.,
                ),
                Some(10),
                &address::fit(p, &self.addresses.label(primary), 13., 135.),
                Kind::Normal,
            ) {
                self.location = true;
            }
        }
        if self.compact {
            if c.button(
                ui,
                r(551. + dx * 0.5, 819. + dy, 193., 40.),
                Some(4),
                "Show panels",
                Kind::Normal,
            ) {
                self.compact = false;
                if self.camera.uv.width() > 0.5 {
                    self.camera.fit(ui.ctx(), false);
                }
            }
            return;
        }
        fx.finish();
        self.setup(ui, c, 1048. + dx, 136., false);
        let mut fx = Motion::new(self, p);
        fx.result(155., vec2(-12., 9.));
        c.glass(map::chart_panel(dy));
        fx.item(65.);
        if ui.rect_contains_pointer(r(330., 542. + dy, 32., 32.)) {
            egui_tooltip(ui, "Save study");
        }
        if ui.rect_contains_pointer(r(366., 542. + dy, 32., 32.)) {
            egui_tooltip(ui, "Save location");
        }
        if c.button(ui, r(330., 542. + dy, 32., 32.), Some(3), "", Kind::Plain) {
            self.save(false)
        }
        if c.button(ui, r(366., 542. + dy, 32., 32.), Some(10), "", Kind::Plain) {
            self.save(true)
        }
        let mode = match self.chart.mode {
            Mode::Daily => "Daily",
            Mode::Weekly => "Weekly",
            Mode::Monthly => "Monthly",
            Mode::Difference => "Difference",
        };
        if self.picker.field(
            ui,
            c,
            r(38., 542. + dy, 187., 32.),
            Menu::Mode,
            23,
            &format!("Chart mode ({mode})"),
        ) {
            self.menu = Some(Menu::Mode)
        }
        if c.button(
            ui,
            r(405., 542. + dy, 121., 32.),
            Some(12),
            "Reset zoom",
            Kind::Normal,
        ) {
            self.chart.reset_zoom(ui.ctx());
        }
        fx.item(128.);
        card(p, r(38., 590. + dy, 488., 272.));
        if let Some(report) = self
            .report
            .as_ref()
            .filter(|r| Some(r.query) == self.query.request())
        {
            let mut chart_ui =
                ui.new_child(UiBuilder::new().max_rect(r(57., 598. + dy, 452., 233.)));
            chart_ui.set_clip_rect(r(45., 591. + dy, 476., 256.));
            chart_ui.spacing_mut().item_spacing = vec2(10., 6.);
            self.chart.show(
                &mut chart_ui,
                report,
                &self.addresses,
                fx.series(205., "explore-series", mode),
            );
            cap(p, 267., 840. + dy, "Date");
        } else {
            c.icon(23, pos2(282., 665. + dy), 28., tone().a);
            center(
                p,
                pos2(282., 705. + dy),
                if self.query.primary.is_none() {
                    "Select a location on the map"
                } else {
                    "Load data to view temperature"
                },
                15.,
                tone().ink,
            );
            center(
                p,
                pos2(282., 730. + dy),
                if self.query.primary.is_none() {
                    "Click the map or search for an address"
                } else {
                    "Choose a period and press Load Data"
                },
                12.,
                tone().mute,
            );
        }
    }
    pub fn setup(&mut self, ui: &mut Ui, c: &Canvas, x: f32, y: f32, analysis: bool) {
        let p = &c.p;
        let (dx, dy) = extra(ui);
        let h = if analysis { 836. } else { 732. } + dy;
        let mut fx = Motion::new(self, p);
        let side = if analysis { -1. } else { 1. };
        fx.panel(0., vec2(12. * side, 0.));
        c.glass(r(x, y, 360., h));
        fx.panel(36., vec2(10. * side, 3.));
        let a = x + 25.;
        card(p, r(x + 12., y + 12., 336., 190.));
        cap(p, a, y + 33., "Locations & period");
        for (i, (label, name, menu)) in [
            (
                "Location",
                self.query
                    .primary
                    .map_or("Select".into(), |place| self.addresses.label(place)),
                Menu::City,
            ),
            (
                "Compare to",
                self.query
                    .comparison
                    .map_or("None".into(), |loc| self.addresses.label(loc)),
                Menu::Compare,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            fx.item(55. + i as f32 * 48.);
            let left = a + 183. * i as f32;
            text(p, left, y + 61., label, 12., tone().mute);
            let rect = r(left, y + 75., 127., 40.);
            let place = if i == 0 {
                self.query.primary
            } else {
                self.query.comparison
            };
            if self.menu.is_none()
                && ui.rect_contains_pointer(rect)
                && let Some(loc) = place.filter(|v| v.custom())
            {
                egui_tooltip(ui, &self.addresses.name(loc));
            }
            if self.picker.field(ui, c, rect, menu, 10, &name) {
                self.menu = Some(menu)
            }
        }
        fx.item(82.);
        if c.button(ui, r(a + 135., y + 75., 40., 40.), Some(1), "", Kind::Plain)
            && let Some(i) = self.query.comparison
        {
            let from = self.camera.uv;
            self.select_city(i);
            if self.page == Page::Explore {
                self.camera.transition_from(ui.ctx(), from, false);
            }
        }
        fx.item(154.);
        text(p, a, y + 135., "Period", 12., tone().mute);
        if self.picker.field(
            ui,
            c,
            r(a, y + 149., 310., 40.),
            Menu::Period,
            13,
            &format!(
                "{}  –  {}",
                self.query.start.format("%d.%m.%Y"),
                self.query.end.format("%d.%m.%Y")
            ),
        ) {
            self.menu = Some(Menu::Period)
        }
        fx.result(92., vec2(9. * side, 6.));
        card(p, r(x + 12., y + 214., 336., 110.));
        cap(p, a, y + 236., "Data coverage");
        fx.item(60.);
        let report = self.current();
        let n = report.map_or(1, |r| r.cities[0].daily.len());
        let full = report.is_some_and(|r| {
            r.cities
                .iter()
                .all(|c| c.stats.as_ref().is_some_and(|s| s.count == n))
        });
        let color = if full {
            success()
        } else if report.is_some() {
            tone().hot
        } else {
            tone().soft
        };
        p.rect_filled(
            r(a + 218., y + 225., 92., 22.),
            11,
            color.gamma_multiply(0.13),
        );
        dot(p, a + 230., y + 236., color);
        center(
            p,
            pos2(a + 269., y + 236.),
            if full {
                "Complete"
            } else if report.is_some() {
                "Partial data"
            } else {
                "No data"
            },
            11.,
            color,
        );
        if self.query.primary.is_none() && self.query.comparison.is_none() {
            text(
                p,
                a,
                y + 270.,
                "Select a location to check coverage",
                12.,
                tone().mute,
            );
            p.rect_filled(r(a, y + 286., 310., 6.), 3, white(22));
        }
        let locations = [self.query.primary, self.query.comparison];
        let paired = locations.iter().all(Option::is_some);
        let width = if paired { 147. } else { 310. };
        for (i, id) in locations.into_iter().enumerate() {
            let Some(id) = id else { continue };
            fx.item(102. + i as f32 * 48.);
            let left = if paired { a + i as f32 * 163. } else { a };
            let count = report
                .and_then(|r| r.cities[i].stats.as_ref())
                .map_or(0, |s| s.count);
            let frac = count as f32 / n.max(1) as f32;
            let label = self.addresses.label(id);
            let name = if paired {
                data::short_name(&label)
            } else {
                &label
            };
            dot(p, left + 4., y + 265., colors()[i]);
            text(
                p,
                left + 13.,
                y + 265.,
                address::fit(p, name, 12., if paired { 72. } else { 208. }),
                12.,
                tone().ink,
            );
            right(
                p,
                left + width,
                y + 265.,
                if report.is_none() {
                    "—".into()
                } else if paired && n > 999 {
                    format!("{count}")
                } else {
                    format!("{count}/{n}")
                },
                tone().ink,
            );
            p.rect_filled(r(left, y + 283., width, 6.), 3, white(22));
            if count > 0 {
                p.rect_filled(
                    r(
                        left,
                        y + 283.,
                        width * frac * fx.trace(110. + i as f32 * 45.),
                        6.,
                    ),
                    3,
                    color,
                );
            }
            text(
                p,
                left,
                y + 305.,
                if report.is_some() {
                    format!("{:.1}%   ·   {} missing", frac * 100., n - count)
                } else {
                    "No readings".into()
                },
                11.,
                tone().mute,
            );
        }
        if analysis {
            fx.panel(150., vec2(-8., 9.));
            self.metrics(ui, c, &mut fx);
        } else {
            fx.result(150., vec2(8., 9.));
            self.results(c, dx, &mut fx);
        }
        fx.panel(200., vec2(0., 10.));
        let busy = self.pending.is_some();
        let action = r(x + 24., y + h - 52., 312., 40.);
        let select = !busy && self.query.primary.is_none();
        if select {
            self.picker.anchor(Menu::City, Source::Select, action);
        }
        if c.button(
            ui,
            action,
            Some(if self.query.primary.is_none() { 10 } else { 26 }),
            if busy {
                "Loading…"
            } else if self.query.primary.is_none() {
                "Select location"
            } else {
                "Load Data"
            },
            Kind::Gold,
        ) {
            if select {
                self.open_at(Menu::City, Source::Select);
            } else {
                self.load(ui.ctx(), false)
            }
        }
    }
    fn results(&self, c: &Canvas, dx: f32, fx: &mut Motion<'_>) {
        let p = &c.p;
        card(p, r(1060. + dx, 472., 336., 317.));
        cap(p, 1073. + dx, 493., "Results");
        let mut end = 1383. + dx;
        for (i, id) in [self.query.primary, self.query.comparison]
            .into_iter()
            .enumerate()
            .rev()
        {
            if let Some(id) = id {
                end = p
                    .text(
                        pos2(end, 493.),
                        Align2::RIGHT_CENTER,
                        address::fit(p, data::short_name(&self.addresses.label(id)), 12., 72.),
                        font(11.),
                        tone().mute,
                    )
                    .left()
                    - 9.;
                dot(p, end, 493., colors()[i]);
                end -= 16.;
            }
        }
        for (i, label) in [
            "Average temperature",
            "Minimum temperature",
            "Maximum temperature",
            "Below freezing days",
        ]
        .iter()
        .enumerate()
        {
            fx.item(55. + i as f32 * 55.);
            let y = [517., 580., 659., 738.][i];
            text(p, 1073. + dx, y, label, 12., tone().mute);
            if i > 0 {
                line(p, 1073. + dx, y - 17., 310.);
            }
            let mut prev = None;
            if let Some(report) = self.current() {
                for (j, city) in report.cities.iter().enumerate() {
                    let x = 1073. + dx + 163. * j as f32;
                    let Some(s) = &city.stats else {
                        text(p, x, y + 26., "—", 16., tone().soft);
                        continue;
                    };
                    let v = [s.avg, s.min.0, s.max.0, s.freezing as f64][i];
                    text(
                        p,
                        x,
                        y + 26.,
                        if i == 3 {
                            format!("{v:.0}")
                        } else {
                            format!("{v:.2} °C")
                        },
                        16.,
                        tone().ink,
                    );
                    if i == 1 || i == 2 {
                        mono(
                            p,
                            x,
                            y + 46.,
                            if i == 1 { &s.min.1 } else { &s.max.1 },
                            tone().soft,
                        );
                    }
                    if let Some(first) = prev {
                        let delta: f64 = v - first;
                        right(
                            p,
                            1383. + dx,
                            y,
                            if i == 3 {
                                format!("Δ {delta:+.0} days")
                            } else {
                                format!("Δ {delta:+.2} °C")
                            },
                            tone().soft,
                        );
                    }
                    prev = Some(v);
                }
            } else {
                text(p, 1073. + dx, y + 25., "—", 16., tone().mute)
            }
        }
    }
}

#[cfg(test)]
#[test]
fn coverage_uses_the_card_width_for_one_or_two_locations() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Explorer {
        art: Art::new(&ctx),
        state: State::new(),
    };
    for page in [Page::Analyze, Page::Explore] {
        app.state.page = page;
        app.state.shown_page = Some(page);
        for paired in [false, true] {
            let mut report = data::example();
            if !paired {
                report.query.comparison = None;
                report.cities.truncate(1);
                report.difference.clear();
            }
            app.state.query = report.query.into();
            app.state.report = Some(report);
            let mut render = |time| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(r(0., 0., 1440., 942.)),
                        time: Some(time),
                        ..Default::default()
                    },
                    |ctx| app.frame(ctx),
                )
            };
            let t = ctx.input(|i| i.time) + 1.;
            render(t);
            let out = render(t + 3.);
            let widths: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Rect(b) if b.fill == success() && b.rect.height() == 6. => {
                        Some(b.rect.width())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(widths, if paired { vec![147., 147.] } else { vec![310.] });
        }
    }
}
