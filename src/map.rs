//! Web Mercator overview and street map. All screen positions, including saved previews,
//! use the same normalized coordinates as the raster produced by tools/map.py.
use super::*;
use data::LABELS;

const WIDTH: f32 = 1440.;
const HEIGHT: f32 = 900.;
const MAX_SCALE: f32 = 9000.;
pub(super) const WEST: f64 = 16.3;
pub(super) const NORTH: f64 = 63.62;
pub(super) const SPAN: f64 = 36.5;

fn project(lat: f64, lon: f64) -> Pos2 {
    let y = lat.to_radians().tan().asinh().to_degrees();
    pos2(
        ((lon - WEST) / SPAN) as f32,
        ((NORTH - y) / (SPAN * 0.625)) as f32,
    )
}
#[cfg(test)]
pub fn city_uv(i: usize) -> Pos2 {
    location_uv(Location::City(i))
}
pub fn location_uv(index: Location) -> Pos2 {
    let (_, lat, lon) = index.info();
    project(lat, lon)
}
fn unproject(uv: Pos2) -> Location {
    let lat = (NORTH - uv.y as f64 * SPAN * 0.625)
        .to_radians()
        .sinh()
        .atan()
        .to_degrees();
    Location::point(lat, WEST + uv.x as f64 * SPAN)
}
fn screen() -> Rect {
    r(0., 0., WIDTH, HEIGHT)
}
pub(super) fn screen_point(uv: Rect, point: Pos2) -> Pos2 {
    screen().min + (point - uv.min) / uv.size() * screen().size()
}
fn uv_point(uv: Rect, pt: Pos2) -> Pos2 {
    uv.min + (pt - screen().min) / screen().size() * uv.size()
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub uv: Rect,
    glide: Option<zoom::Glide<Rect>>,
    size: Vec2,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            uv: r(0., 0., 1., 1.),
            size: screen().size(),
            glide: None,
        }
    }
}
impl Camera {
    fn update(&mut self, ctx: &Context) {
        if let Some(g) = self.glide {
            let t = g.fraction(ctx);
            if t >= 1. {
                self.uv = g.to;
                self.glide = None;
            } else {
                self.uv =
                    Rect::from_min_max(g.from.min.lerp(g.to.min, t), g.from.max.lerp(g.to.max, t));
            }
        }
    }
    pub fn transition_from(&mut self, ctx: &Context, from: Rect, wheel: bool) {
        let to = self.uv;
        if from != to {
            self.glide = Some(zoom::Glide::new(
                ctx,
                from,
                to,
                to.width() / from.width(),
                wheel,
            ));
            self.uv = from;
        }
    }
    pub fn fit(&mut self, ctx: &Context, compact: bool) {
        let from = self.uv;
        self.reset(compact);
        self.transition_from(ctx, from, false);
    }
    fn zoom_by(&mut self, ctx: &Context, anchor: Pos2, factor: f32, wheel: bool) {
        let from = self.uv;
        // Accumulate quick clicks at the destination, anchor at the visible location.
        let target = self.glide.map_or(from, |g| g.to);
        let scale =
            1. / zoom::next_span(from.width(), target.width(), factor, 1. / MAX_SCALE, wheel);
        if (scale * target.width() - 1.).abs() < 0.001 {
            return;
        }
        self.zoom(anchor, scale * from.width());
        self.transition_from(ctx, from, wheel);
    }
    fn factor(self) -> f32 {
        (self.size / screen().size()).max_elem()
    }
    // A wide viewport crops the atlas vertically. Leave enough room for
    // the Danube delta above the chart, without hiding the north under controls.
    fn window(self, origin: Pos2, scale: f32) -> Rect {
        let side = 1. / scale.clamp(1., MAX_SCALE);
        let spare = 1. - self.size.y / HEIGHT / self.factor();
        let top = (spare * 0.55).clamp(0., 0.032) * side;
        let min = pos2(0., top);
        Rect::from_min_size(
            origin.clamp(min, min + Vec2::splat(1. - side)),
            Vec2::splat(side),
        )
    }
    fn resize(&mut self, size: Vec2, compact: bool) {
        if self.size == size {
            return;
        }
        let was_fitted = self.uv == self.overview(compact);
        self.size = size;
        self.uv = if was_fitted {
            self.overview(compact)
        } else {
            self.window(self.uv.min, self.scale())
        };
        if let Some(mut glide) = self.glide {
            glide.from = self.window(glide.from.min, 1. / glide.from.width());
            glide.to = self.window(glide.to.min, 1. / glide.to.width());
            self.glide = Some(glide);
        }
    }
    fn visible(self) -> Rect {
        let span = self.uv.size() * self.size / screen().size() / self.factor();
        Rect::from_min_size(self.uv.min, span)
    }
    fn point(self, pt: Pos2) -> Pos2 {
        screen_point(self.uv, pt) * self.factor()
    }
    fn at(self, pt: Pos2) -> Pos2 {
        uv_point(self.uv, pt / self.factor())
    }
    pub fn reset(&mut self, compact: bool) {
        self.glide = None;
        self.uv = self.overview(compact);
    }
    pub(super) fn overview(self, compact: bool) -> Rect {
        if compact {
            // Keep the wider overview margins out of map-only mode.
            let origin = pos2(
                ((19.362 - WEST) / SPAN) as f32
                    - (self.size.x - WIDTH) * 0.5 / WIDTH * (23.12 / SPAN as f32),
                ((NORTH - 62.6) / (SPAN * 0.625)) as f32,
            );
            self.window(origin, (SPAN as f32 / 23.12 / self.factor()).max(1.))
        } else {
            self.window(Pos2::ZERO, 1.)
        }
    }
    fn scale(self) -> f32 {
        1. / self.uv.width()
    }
    fn pan(&mut self, delta: Vec2) {
        self.glide = None;
        self.uv = self.window(
            self.uv.min - delta / self.factor() / screen().size() * self.uv.size(),
            self.scale(),
        );
    }
    fn zoom(&mut self, anchor: Pos2, factor: f32) {
        self.glide = None;
        let scale = (self.scale() * factor).clamp(1., MAX_SCALE);
        let anchor = anchor / self.factor();
        let point = uv_point(self.uv, anchor);
        self.uv = self.window(point - anchor.to_vec2() / screen().size() / scale, scale);
    }
    pub fn streets(&mut self, place: Location, compact: bool) {
        self.locate(place, compact, 2400.);
    }
    pub fn locate(&mut self, place: Location, compact: bool, scale: f32) {
        self.uv = self.window(Pos2::ZERO, scale);
        self.focus(place, compact);
    }
    pub fn focus(&mut self, index: Location, compact: bool) {
        self.glide = None;
        let target = if compact {
            pos2(720., 430.)
        } else {
            pos2(578., 284.)
        };
        let scale = self.scale();
        self.uv = self.window(
            location_uv(index) - target.to_vec2() / self.factor() / screen().size() / scale,
            scale,
        );
    }
}
pub(super) fn chart_panel(dy: f32) -> Rect {
    r(32., 526. + dy, 500., 342.)
}
fn attribution(dy: f32) -> Rect {
    let chart = chart_panel(dy);
    r(chart.left(), chart.bottom() + 6., chart.width(), 22.)
}
fn map_hint(extra: Vec2) -> Rect {
    r(
        WIDTH + extra.x - 32. - 410.,
        attribution(extra.y).top(),
        410.,
        22.,
    )
}
fn panels(extra: Vec2, compact: bool, location: Option<bool>) -> Vec<Rect> {
    let (x, y) = (extra.x, extra.y);
    let mut rects = vec![
        r(24., 24., 109., 456.),
        r(948. + x, 24., 468., 96.),
        r(146., 28., 411., 48.),
        attribution(y).expand(2.),
        map_hint(extra).expand(2.),
    ];
    if compact {
        rects.push(r(545. + x / 2., 812. + y, 206., 54.));
    } else {
        rects.extend([
            r(1040. + x, 128., 376., 748. + y),
            chart_panel(y).expand(8.),
        ]);
    }
    let left = if compact { 32. } else { 552. + x / 2. };
    if let Some(expanded) = location {
        rects.push(if expanded {
            r(left - 4., 650. + y, 328., 222.)
        } else {
            r(left, 828. + y, 190., 40.)
        });
    }
    rects
}
fn backdrop(p: &Painter, art: &Art, camera: Camera, view: Rect) {
    let Some(tiles) = art.tiles().filter(|_| camera.scale() >= 1.55) else {
        p.image(art.map.id(), view, camera.visible(), Color32::WHITE);
        return;
    };
    for (i, tile) in tiles.iter().enumerate() {
        let origin = pos2((i % 2) as f32 * 0.5, (i / 2) as f32 * 0.5);
        let b = Rect::from_min_size(
            camera.point(origin),
            screen().size() * camera.factor() * 0.5 / camera.uv.size(),
        );
        let clip = b.intersect(view);
        if clip.is_positive() {
            let uv = Rect::from_min_max(
                ((clip.min - b.min) / b.size()).to_pos2(),
                ((clip.max - b.min) / b.size()).to_pos2(),
            );
            p.image(tile.id(), clip, uv, Color32::WHITE);
        }
    }
}
fn caption(p: &Painter, center: Pos2, name: &str, size: f32, color: Color32) {
    let font = font(size);
    for off in [vec2(-1., 0.), vec2(1., 0.), vec2(0., -1.), vec2(0., 1.)] {
        p.text(center + off, Align2::CENTER_CENTER, name, font.clone(), BG);
    }
    p.text(center, Align2::CENTER_CENTER, name, font, color);
}
fn place_label(pt: Pos2, size: Vec2, offset: f32, occupied: &[Rect], view: Rect) -> Option<Rect> {
    let x = size.x / 2. + offset;
    let y = size.y / 2. + offset + 1.;
    for delta in [
        vec2(0., -y),
        vec2(0., y),
        vec2(x, 0.),
        vec2(-x, 0.),
        vec2(x, -y),
        vec2(-x, y),
        vec2(x, y),
        vec2(-x, -y),
    ] {
        let rect = Rect::from_center_size(pt + delta, size);
        if view.shrink(4.).contains_rect(rect) && !occupied.iter().any(|b| b.intersects(rect)) {
            return Some(rect);
        }
    }
    None
}
impl State {
    pub fn map(&mut self, ui: &mut Ui, art: &mut Art) -> Rect {
        let p = ui.painter().clone();
        let view = ui.max_rect();
        self.camera.resize(view.size(), self.compact);
        self.camera.update(ui.ctx());
        let extra = view.size() - screen().size();
        let mut interactive = view;
        let edge = window::edge_width(ui.ctx());
        interactive.min.x += edge;
        interactive.max -= Vec2::splat(edge);
        let response = ui.interact(interactive, Id::new("map"), Sense::click_and_drag());
        let mut occupied = panels(
            extra,
            self.compact,
            self.query.primary.map(|_| self.location),
        );
        if self.pending.is_some() {
            occupied.push(Rect::from_center_size(
                pos2(view.center().x, 54.),
                vec2(265., 50.),
            ));
        }
        let over_panel = |pt| occupied.iter().any(|b| b.contains(pt));
        // A double click includes one ordinary click. Restore the previous
        // selection when that gesture turns out to be a request to fit the map.
        let previous = response.id.with("before-selection");
        let cursor = response
            .hover_pos()
            .filter(|p| self.menu.is_none() && ui.is_enabled() && !over_panel(*p));
        if let Some(pt) = cursor {
            if let Some(factor) = zoom::wheel_factor(ui) {
                self.camera.zoom_by(ui.ctx(), pt, factor, true);
            }
            if response.double_clicked() {
                if let Some((q, city, zoom, shown)) = ui.data(|d| {
                    d.get_temp::<(Selection, Option<Location>, zoom::Timeline, bool)>(previous)
                }) {
                    self.query = q;
                    self.trends.city = city;
                    self.trends.zoom = zoom;
                    self.location = shown;
                }
                self.camera.fit(ui.ctx(), self.compact);
            }
        }
        if response.dragged()
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
        {
            let local = ui
                .ctx()
                .layer_transform_from_global(ui.layer_id())
                .map_or(start, |t| t * start);
            if !over_panel(local) {
                self.camera.pan(response.drag_delta());
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
        }
        let uv = self.camera.visible();
        let scale = self.camera.scale();
        let mut destination = self.camera;
        if let Some(glide) = self.camera.glide {
            destination.uv = glide.to;
        }
        if scale < 32. {
            if scale.max(destination.scale()) >= 1.55 {
                art.prepare_detail(ui.ctx());
            }
            backdrop(&p, art, self.camera, view);
        }
        if scale >= 3.5 {
            let focus = cursor
                .or_else(|| {
                    self.query
                        .primary
                        .map(|loc| self.camera.point(location_uv(loc)))
                })
                .filter(|pt| view.contains(*pt))
                .unwrap_or(view.center());
            self.streets
                .paint(&p, uv, view, destination.visible(), focus);
        } else {
            self.streets.pause();
        }
        for (label, lat, lon) in [
            ("ПОЛЬЩА", 51.3, 22.65),
            ("РУМУНІЯ", 47.15, 25.4),
            ("МОЛДОВА", 47.28, 28.67),
            ("ЧОРНЕ  МОРЕ", 43.65, 32.5),
            ("АЗОВСЬКЕ  МОРЕ", 46., 36.9),
        ] {
            let pt = self.camera.point(project(lat, lon));
            if scale < 3.5 && view.contains(pt) && !over_panel(pt) {
                center(&p, pt, label, 10., Color32::from_rgb(90, 113, 137));
            }
        }
        if let Some(pt) = cursor
            && ui.input(|i| i.modifiers.shift)
        {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            egui_tooltip(ui, &unproject(self.camera.at(pt)).display());
        }
        let mut ids: Vec<_> = self.query.primary.into_iter().collect();
        if let Some(id) = self.query.comparison {
            ids.push(id)
        }
        for i in 0..CITIES.len() {
            if (i < 28 || scale >= 1.35) && !ids.contains(&Location::City(i)) {
                ids.push(Location::City(i));
            }
        }
        let mut markers: Vec<(Location, Pos2)> = vec![];
        let panels_count = occupied.len();
        for id in ids {
            let pt = self.camera.point(location_uv(id));
            if occupied[..panels_count].iter().any(|b| b.contains(pt))
                || !view.contains(pt)
                || markers.iter().any(|(_, q)| q.distance(pt) < 16.)
            {
                continue;
            }
            occupied.push(Rect::from_center_size(
                pt,
                Vec2::splat(if Some(id) == self.query.primary {
                    43.
                } else {
                    13.
                }),
            ));
            markers.push((id, pt));
        }
        let mut hovered = None;
        for &(i, pt) in &markers {
            let primary = Some(i) == self.query.primary;
            let secondary = Some(i) == self.query.comparison;
            let color = if primary {
                GOLD
            } else if secondary {
                CYAN
            } else {
                FG
            };
            if primary {
                let pulse = Motion::new(self, &p).series(0., "selected-point", i);
                if pulse < 1. {
                    p.circle_stroke(
                        pt,
                        20. + 22. * pulse,
                        (2., GOLD.gamma_multiply(0.58 * (1. - pulse))),
                    );
                }
                explore::pin(&p, pt)
            } else {
                p.circle(pt, if secondary { 6. } else { 4. }, color, (1.8, BG));
            }
            let size = if primary || secondary {
                15.
            } else if matches!(i, Location::City(0..26)) {
                13.
            } else {
                11.
            };
            let address;
            let label = match i {
                Location::City(i) => LABELS[i],
                _ => {
                    address = address::fit(&p, &self.addresses.label(i), size, 238.);
                    &address
                }
            };
            let dims = p.layout_no_wrap(label.to_owned(), font(size), FG).size() + vec2(5., 3.);
            let rect = place_label(pt, dims, if primary { 24. } else { 9. }, &occupied, view);
            if let Some(b) = rect {
                caption(&p, b.center(), label, size, color);
                occupied.push(b);
            }
            if let Some(pos) = cursor
                && (pt.distance(pos) <= if primary { 21. } else { 10. }
                    || rect.is_some_and(|b| b.contains(pos)))
            {
                hovered = Some(i);
                p.circle_stroke(pt, 11., (1.5, GOLD));
            }
        }
        if let Some(i) = hovered
            && !ui.input(|i| i.modifiers.shift)
        {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let (_, lat, lon) = i.info();
            egui_tooltip(
                ui,
                &format!("{}  ·  {lat:.6}° N   {lon:.6}° E", self.addresses.name(i)),
            );
        }
        if let Some(pt) = cursor
            && (response.clicked() || response.secondary_clicked())
            && !response.double_clicked()
        {
            let exact = unproject(self.camera.at(pt));
            let loc = if ui.input(|i| i.modifiers.shift) {
                exact
            } else {
                hovered.unwrap_or(exact)
            };
            ui.ctx().request_repaint();
            self.addresses.outside_until = 0.;
            if !exact.in_ukraine() || !loc.in_ukraine() {
                ui.data_mut(|d| {
                    d.remove::<(Selection, Option<Location>, zoom::Timeline, bool)>(previous)
                });
                self.addresses.outside_until = ui.input(|i| i.time) + 2.3;
                ui.ctx().request_repaint();
            } else if response.secondary_clicked() {
                if Some(loc) != self.query.primary {
                    self.addresses.retry_if_missing(loc);
                    self.query.comparison = Some(loc);
                }
            } else {
                ui.data_mut(|d| {
                    d.insert_temp(
                        previous,
                        (
                            self.query,
                            self.trends.city,
                            self.trends.zoom,
                            self.location,
                        ),
                    )
                });
                self.addresses.retry_if_missing(loc);
                self.query_select(loc);
            }
        }
        let time = ui.input(|i| i.time);
        if self.addresses.outside_until > time {
            let rect = Rect::from_center_size(pos2(view.center().x, 120.), vec2(303., 37.));
            p.rect(
                rect,
                12,
                BG,
                (1., GOLD.gamma_multiply(0.5)),
                StrokeKind::Inside,
            );
            center(
                &p,
                rect.center(),
                "Select a location within Ukraine",
                13.,
                GOLD,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    self.addresses.outside_until - time,
                ));
        }
        // A scale bar in kilometres at the displayed latitude.
        let pt = pos2(899. + extra.x, 840. + extra.y);
        let y = (NORTH - self.camera.at(pt).y as f64 * SPAN * 0.625).to_radians();
        let km_per_pixel = (111.32 * SPAN / y.cosh()) as f32 * uv.width() / view.width();
        let km = [
            200., 100., 50., 20., 10., 5., 2., 1., 0.5, 0.2, 0.1, 0.05, 0.02, 0.01,
        ]
        .into_iter()
        .find(|k| k / km_per_pixel <= 114.)
        .unwrap_or(0.01);
        let w = km / km_per_pixel;
        p.hline(pt.x..=pt.x + w, pt.y, (1., MID));
        for x in [pt.x, pt.x + w] {
            p.vline(x, (pt.y - 4.)..=pt.y, (1., MID));
        }
        mono(
            &p,
            pt.x,
            pt.y - 14.,
            if km < 1. {
                format!("{:.0} m", km * 1000.)
            } else {
                format!("{km} km")
            },
            MID,
        );
        let strip = attribution(extra.y);
        p.rect_filled(strip, 7, Color32::from_black_alpha(160));
        let osm = "© OpenStreetMap contributors";
        let source = p.text(
            strip.center(),
            Align2::CENTER_CENTER,
            format!("{osm} · geoBoundaries   /   Natural Earth   /   GeoNames"),
            font(11.),
            MID,
        );
        let width = p.layout_no_wrap(osm.into(), font(11.), MID).size().x;
        let credit = r(source.left(), strip.top(), width, strip.height());
        if ui
            .interact(credit, Id::new("osm-credit"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            ui.ctx()
                .open_url(OpenUrl::new_tab("https://www.openstreetmap.org/copyright"));
        }
        let tip = map_hint(extra);
        p.rect_filled(tip, 7, Color32::from_black_alpha(170));
        center(
            &p,
            tip.center(),
            "Click to select    ·    Shift + click for exact point    ·    Right-click to compare",
            11.,
            FG,
        );
        uv
    }
    pub fn map_controls(&mut self, ui: &mut Ui, c: &Canvas) {
        let dx = ui.max_rect().width() - WIDTH;
        // Street labels are much denser than the overview. Frost the map controls too.
        if c.street_blur.is_some() {
            for b in [
                r(150., 32., 119., 40.),
                r(277., 32., 105., 40.),
                r(390., 32., 158., 40.),
                r(957. + dx, 32., 93., 40.),
            ] {
                c.glass(b);
            }
        }
        if c.button(
            ui,
            self.picker
                .anchor(Menu::City, Source::Search, r(390., 32., 158., 40.)),
            Some(5),
            "Search address",
            Kind::Normal,
        ) {
            self.open_at(Menu::City, Source::Search);
        }
        let streets = r(150., 32., 119., 40.);
        if self.query.primary.is_none() {
            self.picker.anchor(Menu::City, Source::Streets, streets);
        }
        if c.button(ui, streets, Some(10), "Streets", Kind::Normal) {
            if let Some(place) = self.query.primary {
                let from = self.camera.uv;
                self.camera.streets(place, self.compact);
                self.camera.transition_from(ui.ctx(), from, false);
            } else {
                self.open_at(Menu::City, Source::Streets);
            }
        }
        if c.button(
            ui,
            r(277., 32., 105., 40.),
            Some(4),
            if self.compact { "Panels" } else { "Map only" },
            Kind::Normal,
        ) {
            self.compact = !self.compact;
            if self.camera.scale() < 2. {
                self.camera.fit(ui.ctx(), self.compact);
            }
        }
        if c.button(
            ui,
            r(957. + dx, 32., 93., 40.),
            Some(11),
            "Fit map",
            Kind::Normal,
        ) {
            self.camera.fit(ui.ctx(), self.compact);
        }
        for i in 0..2 {
            if c.button(
                ui,
                r(1367. + dx, 32. + 40. * i as f32, 40., 40.),
                Some(6 + i),
                "",
                Kind::Plain,
            ) {
                let center = if let Some(place) = self.query.primary
                    && let pt = self.camera.point(location_uv(place))
                    && ui.max_rect().contains(pt)
                    && !panels(
                        ui.max_rect().size() - screen().size(),
                        self.compact,
                        Some(self.location),
                    )
                    .iter()
                    .any(|b| b.contains(pt))
                {
                    pt
                } else {
                    if self.compact {
                        ui.max_rect().center()
                    } else {
                        pos2(
                            575. + dx * 0.5,
                            325. + (ui.max_rect().height() - HEIGHT) * 0.5,
                        )
                    }
                };
                self.camera
                    .zoom_by(ui.ctx(), center, if i == 0 { 1.8 } else { 1. / 1.8 }, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credits_follow_the_chart_and_click_guard_on_resize() {
        for extra in [Vec2::ZERO, vec2(204., 0.), vec2(0., 150.)] {
            let chart = chart_panel(extra.y);
            let strip = attribution(extra.y);
            assert_eq!(chart.x_range(), strip.x_range());
            assert!(chart.bottom() < strip.top() && strip.bottom() < HEIGHT + extra.y);
            assert_eq!(strip.y_range(), map_hint(extra).y_range());
            for compact in [true, false] {
                assert!(
                    panels(extra, compact, None)
                        .iter()
                        .any(|b| b.contains_rect(strip))
                );
            }
        }
    }

    #[test]
    fn country_and_cities_fit() {
        for compact in [false, true] {
            let mut camera = Camera::default();
            camera.reset(compact);
            for (lat, lon) in [
                (48.42, 22.137),
                (49.25, 40.22758),
                (52.379, 33.2),
                (44.381, 33.74),
                (45.3, 28.2),
            ] {
                let pt = screen_point(camera.uv, project(lat, lon));
                assert!(
                    screen().contains(pt)
                        && !panels(Vec2::ZERO, compact, Some(true))
                            .iter()
                            .any(|b| b.contains(pt)),
                    "{pt:?}"
                );
            }
            for (i, city) in CITIES.iter().enumerate() {
                let uv = city_uv(i);
                let pt = screen_point(camera.uv, uv);
                assert!(
                    screen().contains(pt)
                        && !panels(Vec2::ZERO, compact, Some(true))
                            .iter()
                            .any(|b| b.contains(pt)),
                    "{city:?}: {pt:?}"
                );
                assert!(uv_point(camera.uv, pt).distance(uv) < 0.00001);
                assert!(!CITIES[..i].iter().any(|other| other.0 == city.0));
                assert!(!LABELS[..i].contains(&LABELS[i]));
            }
        }
    }
    #[test]
    fn resized_overview_keeps_the_southwest_clear_of_the_chart() {
        let mut camera = Camera::default();
        for width in [1440., 1512., 1555., 1600., 1636., 1440.] {
            let size = vec2(width, HEIGHT);
            camera.resize(size, false);
            let delta = camera.point(project(45.42, 28.28));
            assert!(delta.x > 532. || delta.y < 526., "{width}: {delta:?}");
            let center = camera.point(project(48.5, 31.18));
            let available = (125. + width - 392.) * 0.5;
            assert!((center.x - available).abs() < 24.);
            let visible = camera.visible();
            assert!(r(0., 0., 1., 1.).expand(0.0001).contains_rect(visible));
            camera.zoom(center, 1.8);
            assert!(camera.point(project(48.5, 31.18)).distance(center) < 0.01);
            camera.reset(false);
            assert_eq!(camera.visible(), visible);
        }
    }
    #[test]
    fn rapid_zoom_is_continuous_anchored_and_interruptible() {
        let ctx = Context::default();
        let mut camera = Camera::default();
        let anchor = camera.point(city_uv(1));
        let tick = |c: &mut Camera, time| {
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| c.update(ctx),
            );
        };
        tick(&mut camera, 0.);
        camera.zoom_by(&ctx, anchor, 1.8, false);
        tick(&mut camera, 0.17);
        assert!((1.01..1.79).contains(&camera.scale()));
        let before = camera.uv;
        camera.zoom_by(&ctx, anchor, 1.8, false);
        assert_eq!(before, camera.uv);
        for time in [0.18, 0.3, 0.44, 0.8] {
            tick(&mut camera, time);
            assert!(camera.point(city_uv(1)).distance(anchor) < 0.01);
        }
        assert!((camera.scale() - 1.8 * 1.8).abs() < 0.001);
        camera.zoom_by(&ctx, anchor, 1. / 1.8, false);
        tick(&mut camera, 1.);
        assert!((1.8..3.24).contains(&camera.scale()));
        camera.pan(vec2(-20., 0.));
        let stopped = camera.uv;
        tick(&mut camera, 2.);
        assert_eq!(stopped, camera.uv);
        camera.streets(Location::City(1), false);
        camera.fit(&ctx, false);
        tick(&mut camera, 2.45);
        assert!((2.0..2000.).contains(&camera.scale()));
        tick(&mut camera, 3.1);
        assert_eq!(camera.uv, Camera::default().uv);
    }
    #[test]
    fn mercator_reference_and_zoom() {
        let mut c = Camera::default();
        let kyiv = screen_point(c.uv, city_uv(0));
        assert!(kyiv.distance(pos2(561.1, 197.6)) < 1.);
        c.zoom(kyiv, 2.);
        assert!(screen_point(c.uv, city_uv(0)).distance(kyiv) < 0.01);
        c.pan(vec2(14., 22.));
        assert!(screen_point(c.uv, city_uv(0)).distance(kyiv + vec2(14., 22.)) < 0.01);
        c.zoom(kyiv, 10000.);
        assert!((c.scale() - MAX_SCALE).abs() < 10.);
        for i in 0..CITIES.len() {
            c.focus(Location::City(i), false);
            let pt = screen_point(c.uv, city_uv(i));
            assert!(
                !panels(Vec2::ZERO, false, Some(true))
                    .iter()
                    .any(|b| b.contains(pt))
                    && screen().contains(pt)
            );
        }
        for direction in [-1., 1.] {
            c.pan(Vec2::splat(direction * 1e6));
            assert!(r(0., 0., 1., 1.).expand(0.0001).contains_rect(c.uv));
        }
        c.zoom(kyiv, 0.00001);
        assert_eq!(c.uv, Camera::default().uv);
    }
    #[test]
    fn label_avoids_own_pin_and_neighbours() {
        let pt = pos2(500., 200.);
        let mut occupied = vec![Rect::from_center_size(pt, Vec2::splat(13.))];
        for _ in 0..3 {
            let b = place_label(pt, vec2(65., 18.), 9., &occupied, screen()).unwrap();
            assert!(occupied.iter().all(|o| !o.intersects(b)));
            occupied.push(b);
        }
    }

    #[test]
    fn street_selection_round_trip_after_zoom_and_resize() {
        for size in [vec2(1440., 900.), vec2(1635.5, 900.), vec2(1440., 1080.)] {
            let mut c = Camera {
                size,
                ..Default::default()
            };
            for (lat, lon) in [(49.84193, 24.03151), (48.88623, 38.123445)] {
                let loc = Location::point(lat, lon);
                c.streets(loc, false);
                let anchor = c.point(location_uv(loc));
                for factor in [1., 4.] {
                    c.zoom(anchor, factor);
                    let pt = c.point(location_uv(loc));
                    assert!(pt.distance(anchor) < 1.);
                    let (_, y, x) = unproject(c.at(pt)).info();
                    assert!((lat - y).abs() < 0.000002 && (lon - x).abs() < 0.000002);
                }
            }
        }
    }
}
