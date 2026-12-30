//! Web Mercator overview and street map. All screen positions, including saved previews,
//! use the same normalized coordinates as the raster produced by tools/map.py.
use super::*;
use data::LABELS;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub labels: bool,
    pub borders: bool,
    pub language: usize,
    pub sensitivity: u16,
    pub remember: bool,
    pub position: Option<[f32; 3]>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            labels: true,
            borders: true,
            language: 0,
            sensitivity: 100,
            remember: true,
            position: None,
        }
    }
}
impl Options {
    pub fn validate(&mut self) {
        if self.language > 2 {
            self.language = 0;
        }
        if !(50..=200).contains(&self.sensitivity) || !self.sensitivity.is_multiple_of(10) {
            self.sensitivity = 100;
        }
        if !self.remember
            || self.position.is_some_and(|[x, y, z]| {
                !(-0.125..=1.125).contains(&x)
                    || !(-0.125..=1.125).contains(&y)
                    || !(1.0..=MAX_SCALE + 5.).contains(&z)
            })
        {
            self.position = None;
        }
    }
    fn ukrainian(self) -> bool {
        match self.language {
            1 => false,
            2 => true,
            _ => locale::uk(),
        }
    }
    fn city(self, i: usize) -> &'static str {
        if self.ukrainian() {
            LABELS[i]
        } else {
            CITIES[i].0
        }
    }
    fn wheel(self, ui: &Ui) -> Option<f32> {
        zoom::wheel_factor(ui).map(|factor| factor.powf(self.sensitivity as f32 / 100.))
    }
}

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
pub fn city_uv(i: usize) -> Pos2 {
    static PROJECTED: std::sync::LazyLock<[Pos2; CITIES.len()]> =
        std::sync::LazyLock::new(|| CITIES.map(|(_, lat, lon)| project(lat, lon)));
    PROJECTED[i]
}
pub fn location_uv(index: Location) -> Pos2 {
    if let Location::City(i) = index {
        return city_uv(i);
    }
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
    pub atlas: bool,
    glide: Option<zoom::Glide<Rect>>,
    size: Vec2,
    pixel_ratio: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            uv: r(0., 0., 1., 1.),
            atlas: false,
            size: screen().size(),
            pixel_ratio: 1.,
            glide: None,
        }
    }
}
impl Camera {
    pub fn bookmark(mut self, compact: bool) -> Option<[f32; 3]> {
        if let Some(g) = self.glide {
            self.uv = g.to;
        }
        if self.uv == self.overview(compact) {
            return None;
        }
        let center =
            self.at(atlas::map_rect(Rect::from_min_size(Pos2::ZERO, self.size), compact).center());
        Some([center.x, center.y, self.scale().min(MAX_SCALE)])
    }
    pub(super) fn restore(&mut self, [x, y, scale]: [f32; 3], compact: bool) {
        let center = atlas::map_rect(Rect::from_min_size(Pos2::ZERO, self.size), compact).center();
        self.glide = None;
        self.uv = self.window(
            pos2(x, y) - center.to_vec2() / screen().size() / self.factor() / scale,
            scale,
        );
    }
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
        if interface::options().reduced {
            self.glide = None;
            ctx.request_repaint();
            return;
        }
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
    pub fn zoom_by(&mut self, ctx: &Context, anchor: Pos2, factor: f32, wheel: bool) {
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
        if self.atlas {
            return Rect::from_min_size(
                origin.clamp(
                    pos2(-0.125 * side, -0.125 * side),
                    pos2(1. - 0.875 * side, 1. - 0.875 * side),
                ),
                Vec2::splat(side),
            );
        }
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
        if self.atlas {
            let center = pos2(
                (self.size.x + 96. - if compact { 0. } else { 367. }) * 0.5,
                (self.size.y - 32.) * 0.5,
            );
            let width = self.size.x - 96. - if compact { 0. } else { 367. };
            let px = ((width - 65.) / 18.2).min((self.size.y - 200.) / 12.5);
            let scale = (px * SPAN as f32 / WIDTH / self.factor()).max(1.);
            return self.window(
                project(48.55, 31.18) - center.to_vec2() / screen().size() / self.factor() / scale,
                scale,
            );
        }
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
        // At street entry, pick the closest native OSM resolution so the
        // embedded labels land at 1:1 even with Windows display scaling.
        let scale = if scale == 2400. {
            let world = WIDTH * self.factor() * self.pixel_ratio * 360. / SPAN as f32;
            let z = (scale * world / 256.).log2().round().min(19.);
            256. * z.exp2() / world
        } else {
            scale
        };
        self.uv = self.window(Pos2::ZERO, scale);
        self.focus(place, compact);
    }
    pub fn focus(&mut self, index: Location, compact: bool) {
        self.glide = None;
        let target = if self.atlas {
            pos2(
                (self.size.x + 96. - if compact { 0. } else { 367. }) * 0.5,
                (self.size.y - 32.) * 0.5,
            )
        } else if compact {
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
// Raster art includes a 12.5% geographic gutter on all four sides.
pub fn raster(uv: Rect) -> Rect {
    Rect::from_min_size(
        (uv.min.to_vec2() * 0.8 + Vec2::splat(0.1)).to_pos2(),
        uv.size() * 0.8,
    )
}
// A timed transition finishes even if the wheel stops right on the threshold.
fn street_opacity(ctx: &Context, scale: f32) -> f32 {
    let t = ctx.animate_bool_with_time(
        Id::new("explore-street-transition"),
        scale >= 3.5,
        crate::interface::duration(0.36),
    );
    // Finish early during large jumps, while the overview is still available.
    smooth_range(t, 0., 1.).max(smooth_range(scale, 6., 12.)) * smooth_range(scale, 1.8, 3.5)
}
fn smooth_range(value: f32, start: f32, end: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Zoom is relative to the initial fit, so a wider window still starts with five cities.
fn city_group(index: usize) -> usize {
    match index {
        0..=4 => 0,
        7..=12 | 26 | 27 => 1,
        5..=25 => 2,
        _ => 3,
    }
}

// Finish each fade even when the user stops scrolling just past a threshold.
fn city_opacities(ctx: &Context, zoom: f32) -> [f32; 4] {
    let fade = |group: usize, threshold: f32| {
        ctx.animate_bool_with_time(
            Id::new(("preview-cities", group)),
            zoom >= threshold,
            crate::interface::duration(0.22),
        )
    };
    [1., fade(1, 1.22), fade(2, 1.63), fade(3, 2.24)]
}

// A local camera reuses Explore projection and gestures without touching its
// selection, network street layer, or persisted position.
pub fn preview(ui: &mut Ui, c: &Canvas, view: Rect, options: Options, slot: &mut Option<Camera>) {
    let t = tone();
    let ctx = ui.ctx().clone();
    let p = c.p.with_clip_rect(view);
    let mut initial = Camera {
        atlas: true,
        size: view.size(),
        ..Default::default()
    };
    let px = ((view.width() - 48.) / 18.2).min((view.height() - 54.) / 12.5);
    let scale = (px * SPAN as f32 / WIDTH / initial.factor()).max(1.);
    initial.uv = initial.window(
        project(48.55, 31.18) - view.size() * 0.5 / screen().size() / initial.factor() / scale,
        scale,
    );
    let cam = slot.get_or_insert(initial);
    if cam.size != view.size() {
        *cam = initial;
    }
    cam.update(&ctx);
    let response = ui.interact(view, Id::new("preview-map"), Sense::click_and_drag());
    let center = (view.size() * 0.5).to_pos2();
    let zoom_box = r(view.right() - 54., view.top() + 14., 40., 80.);
    if let Some(pos) = response.hover_pos().filter(|pt| !zoom_box.contains(*pt)) {
        ctx.set_cursor_icon(CursorIcon::Grab);
        if let Some(f) = options.wheel(ui) {
            cam.preview_zoom(&ctx, (pos - view.min).to_pos2(), f, true);
        }
    }
    if response.dragged() && !interface::grabbing(ui.ctx()) {
        cam.pan(response.drag_delta());
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    }
    let y = view.bottom() + 44.;
    text(
        &c.p,
        view.left(),
        y,
        "Scroll to zoom   ·   Drag to pan",
        13.,
        t.mute,
    );
    if c.button(
        ui,
        r(view.right() - 194., y - 19., 194., 38.),
        Some(12),
        "Reset view",
        Kind::Normal,
    ) || response.double_clicked()
    {
        let from = cam.uv;
        *cam = initial;
        cam.transition_from(&ctx, from, false);
    }
    let zoom = cam.scale() / initial.scale();
    if zoom > 1.03
        || cam
            .glide
            .is_some_and(|g| g.to.width() < initial.uv.width() / 1.03)
    {
        c.art.request_preview_detail();
    }
    let tiles = c.art.tiles_for(options.borders);
    let ready = ctx.animate_bool_with_time(
        Id::new("preview-detail-ready"),
        tiles.is_some(),
        crate::interface::duration(0.18),
    );
    let blend = if tiles.is_some() {
        ready * smooth_range(zoom, 1.03, 1.42)
    } else {
        0.
    };
    if blend < 1. {
        p.image(
            c.art.map_layer(&ctx, options.borders),
            view,
            raster(cam.visible()),
            Color32::WHITE,
        );
    }
    if let Some(tiles) = tiles.filter(|_| blend > 0.) {
        let mut detail = p.clone();
        detail.multiply_opacity(blend);
        draw_tiles(&detail, tiles, *cam, view);
    }
    let mut occupied = vec![zoom_box.expand(4.)];
    let mut markers = Vec::new();
    let groups = city_opacities(&ctx, zoom);
    for i in 0..CITIES.len() {
        let opacity = groups[city_group(i)];
        if opacity <= 0. {
            continue;
        }
        let pt = view.min + cam.point(location_uv(Location::City(i))).to_vec2();
        if !view.shrink(6.).contains(pt) || occupied.iter().any(|b| b.contains(pt)) {
            continue;
        }
        let radius = if i == 0 { 10. } else { 4. };
        occupied.push(Rect::from_center_size(pt, Vec2::splat(radius * 2. + 4.)));
        let edge = (pt - view.min).min(view.max - pt).min_elem();
        let mut marker = p.clone();
        marker.multiply_opacity(opacity * smooth_range(edge, 6., 18.));
        if i == 0 {
            marker.circle_stroke(pt, 10., (2., t.a));
        }
        marker.circle(
            pt,
            if i == 0 { 5. } else { 3.5 },
            if i == 0 { t.a } else { t.ink },
            (1.4, t.surface),
        );
        markers.push((i, pt, marker));
    }
    if options.labels {
        for (i, pt, marker) in markers {
            let name = options.city(i);
            let size = if i == 0 { 15. } else { 12. };
            let dims = p.layout_no_wrap(name.into(), font(size), t.ink).size() + vec2(4., 2.);
            if let Some(b) = place_label(pt, dims, if i == 0 { 13. } else { 6. }, &occupied, view) {
                caption(
                    &marker,
                    b.center(),
                    name,
                    size,
                    if i == 0 { t.a } else { t.ink },
                );
                occupied.push(b);
            }
        }
    }
    p.rect_stroke(view, 0, (1., t.grid), StrokeKind::Inside);
    p.rect(zoom_box, 7, t.surface, (1., t.edge), StrokeKind::Inside);
    for i in 0..2 {
        if c.button(
            ui,
            r(zoom_box.left(), zoom_box.top() + 40. * i as f32, 40., 40.),
            Some(6 + i),
            "",
            Kind::Plain,
        ) {
            cam.preview_zoom(&ctx, center, if i == 0 { 1.8 } else { 1. / 1.8 }, false);
        }
    }
}
impl Camera {
    #[cfg(feature = "proof")]
    pub fn preview_kyiv(&mut self, scale: f32) {
        self.glide = None;
        self.uv = self.window(
            location_uv(Location::City(0))
                - self.size * 0.5 / screen().size() / self.factor() / scale,
            scale,
        );
    }
    fn preview_zoom(&mut self, ctx: &Context, anchor: Pos2, factor: f32, wheel: bool) {
        let span = self.glide.map_or(self.uv, |g| g.to).width();
        self.zoom_by(ctx, anchor, factor.min((span * 8.).max(1.)), wheel);
    }
}

fn backdrop(p: &Painter, art: &Art, camera: Camera, view: Rect) {
    let tiles = art.tiles_for(locale::prefs().map.borders);
    let zoom = camera.scale();
    let ready = p.ctx().animate_bool_with_time(
        Id::new((
            "map-detail-ready",
            art.theme_id,
            locale::prefs().map.borders,
        )),
        tiles.is_some(),
        interface::duration(0.16),
    );
    let blend = if tiles.is_some() {
        ready * smooth_range(zoom, 1.55, 1.85)
    } else {
        0.
    };
    if blend < 1. {
        p.image(
            art.map_layer(p.ctx(), locale::prefs().map.borders),
            view,
            raster(camera.visible()),
            Color32::WHITE,
        );
    }
    if let Some(tiles) = tiles.filter(|_| blend > 0.) {
        let mut detail = p.clone();
        detail.multiply_opacity(blend);
        draw_tiles(&detail, tiles, camera, view);
    }
}

fn draw_tiles(p: &Painter, tiles: &[TextureHandle], camera: Camera, view: Rect) {
    for (i, tile) in tiles.iter().enumerate() {
        let origin = pos2(
            (i % 2) as f32 * 0.625 - 0.125,
            (i / 2) as f32 * 0.625 - 0.125,
        );
        let b = Rect::from_min_size(
            view.min + camera.point(origin).to_vec2(),
            screen().size() * camera.factor() * 0.625 / camera.uv.size(),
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
pub(super) fn caption(p: &Painter, center: Pos2, name: &str, size: f32, color: Color32) {
    let font = font(size);
    for off in [vec2(-1., 0.), vec2(1., 0.), vec2(0., -1.), vec2(0., 1.)] {
        p.text(
            center + off,
            Align2::CENTER_CENTER,
            name,
            font.clone(),
            tone().surface,
        );
    }
    p.text(center, Align2::CENTER_CENTER, name, font, color);
}
pub(super) fn place_label(
    pt: Pos2,
    size: Vec2,
    offset: f32,
    occupied: &[Rect],
    view: Rect,
) -> Option<Rect> {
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
        let p = if self.atlas.enabled {
            p.with_clip_rect(atlas::map_rect(view, self.compact))
        } else {
            p
        };
        self.camera.pixel_ratio = ui.ctx().pixels_per_point();
        self.camera.resize(view.size(), self.compact);
        let options = locale::prefs().map;
        if let Some(saved) = self.atlas.restore_view.take().filter(|_| options.remember) {
            self.camera.restore(saved, self.compact);
        }
        self.camera.update(ui.ctx());
        let extra = view.size() - screen().size();
        let mut interactive = p.clip_rect();
        let edge = window::edge_width(ui.ctx());
        interactive.min.x += edge;
        interactive.max -= Vec2::splat(edge);
        let response = ui.interact(interactive, Id::new("map"), Sense::click_and_drag());
        let mut occupied = if self.atlas.enabled {
            crate::atlas::map_guards(view, self.compact)
        } else {
            panels(
                extra,
                self.compact,
                self.query.primary.map(|_| self.location),
            )
        };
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
            if let Some(factor) = options.wheel(ui) {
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
            && !interface::grabbing(ui.ctx())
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
        let street_alpha = street_opacity(ui.ctx(), scale);
        let streets_active = scale >= 3.5;
        if streets_active || street_alpha > 0. {
            let focus = cursor
                .or_else(|| {
                    self.query
                        .primary
                        .map(|loc| self.camera.point(location_uv(loc)))
                })
                .filter(|pt| view.contains(*pt))
                .unwrap_or(view.center());
            let mut street_painter = p.clone();
            street_painter.multiply_opacity(street_alpha);
            self.streets.classic_glass = !self.atlas.enabled;
            self.streets.paint(
                &street_painter,
                uv,
                view,
                destination.visible(),
                focus,
                !streets_active,
            );
        } else {
            self.streets.pause();
        }
        let mut overview_labels = p.clone();
        overview_labels.multiply_opacity(1. - street_alpha);
        for (label, lat, lon) in [
            ("ПОЛЬЩА", 51.3, 22.65),
            ("РУМУНІЯ", 47.15, 25.4),
            ("МОЛДОВА", 47.28, 28.67),
            ("ЧОРНЕ  МОРЕ", 43.65, 32.5),
            ("АЗОВСЬКЕ  МОРЕ", 46., 36.9),
        ] {
            let pt = self.camera.point(project(lat, lon));
            if street_alpha < 1. && view.contains(pt) && !over_panel(pt) {
                let name = if self.atlas.enabled && !options.ukrainian() {
                    match label {
                        "ПОЛЬЩА" => "POLAND",
                        "РУМУНІЯ" => "ROMANIA",
                        "МОЛДОВА" => "MOLDOVA",
                        "ЧОРНЕ  МОРЕ" => "BLACK SEA",
                        _ => "SEA OF AZOV",
                    }
                } else {
                    label
                };
                center(&overview_labels, pt, name, 11., tone().mute);
            }
        }
        if let Some(pt) = cursor
            && ui.input(|i| i.modifiers.shift)
        {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            egui_tooltip(ui, &unproject(self.camera.at(pt)).display());
        }
        let mut ids = Vec::with_capacity(CITIES.len() + 2);
        ids.extend(self.query.primary);
        if let Some(id) = self.query.comparison {
            ids.push(id)
        }
        for i in 0..CITIES.len() {
            if (i < 28 || scale >= 1.55)
                && self.query.primary != Some(Location::City(i))
                && self.query.comparison != Some(Location::City(i))
            {
                ids.push(Location::City(i));
            }
        }
        let mut markers: Vec<(Location, Pos2)> = Vec::with_capacity(ids.len());
        let panels_count = occupied.len();
        for id in ids {
            let pt = self.camera.point(location_uv(id));
            if occupied[..panels_count].iter().any(|b| b.contains(pt))
                || !view.contains(pt)
                || markers.iter().any(|(_, q)| q.distance_sq(pt) < 16. * 16.)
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
                tone().a
            } else if secondary {
                tone().b
            } else {
                tone().ink
            };
            if primary {
                let pulse = Motion::new(self, &p).series(0., "selected-point", i);
                if pulse < 1. {
                    p.circle_stroke(
                        pt,
                        20. + 22. * pulse,
                        (2., tone().a.gamma_multiply(0.58 * (1. - pulse))),
                    );
                }
                explore::pin(&p, pt)
            } else {
                p.circle(
                    pt,
                    if secondary { 6. } else { 4. },
                    color,
                    (1.8, tone().surface),
                );
            }
            let size = if self.atlas.enabled && primary {
                20.
            } else if primary || secondary {
                15.
            } else if matches!(i, Location::City(0..26)) {
                13.
            } else {
                11.
            };
            let address;
            let label = match i {
                Location::City(i) => {
                    if self.atlas.enabled {
                        options.city(i)
                    } else {
                        LABELS[i]
                    }
                }
                _ => {
                    address = address::fit(&p, &self.addresses.label(i), size, 238.);
                    &address
                }
            };
            let dims = p
                .layout_no_wrap(label.to_owned(), font(size), tone().ink)
                .size()
                + vec2(5., 3.);
            let rect = if options.labels || !matches!(i, Location::City(_)) {
                place_label(
                    pt,
                    dims,
                    if primary { 24. } else { 9. },
                    &occupied,
                    p.clip_rect(),
                )
            } else {
                None
            };
            if let Some(b) = rect {
                caption(&p, b.center(), label, size, color);
                occupied.push(b);
            }
            if let Some(pos) = cursor
                && (pt.distance(pos) <= if primary { 21. } else { 10. }
                    || rect.is_some_and(|b| b.contains(pos)))
            {
                hovered = Some(i);
                p.circle_stroke(pt, 11., (1.5, tone().a));
            }
        }
        if let Some(i) = hovered
            && !ui.input(|i| i.modifiers.shift)
        {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let (_, lat, lon) = i.info();
            egui_tooltip(
                ui,
                &format!(
                    "{}  ·  {}",
                    match i {
                        Location::City(index) => options.city(index).to_owned(),
                        _ => self.addresses.name(i),
                    },
                    locale::coords(lat, lon, 6)
                ),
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
            if (hovered.is_none() && !exact.in_ukraine()) || !loc.in_ukraine() {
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
        let remaining = self.addresses.outside_until - time;
        if let Some((_, alpha)) = motion::popup(
            ui.ctx(),
            Id::new("outside-ukraine"),
            (remaining > 0.18).then_some(()),
            0.18,
            0.18,
        ) {
            let mut p = p.clone();
            p.multiply_opacity(alpha);
            let rect = Rect::from_center_size(
                pos2(
                    p.clip_rect().center().x,
                    120. - interface::travel(6.) * (1. - alpha),
                ),
                vec2(303., 37.),
            );
            p.rect(
                rect,
                12,
                tone().surface,
                (1., tone().a.gamma_multiply(0.5)),
                StrokeKind::Inside,
            );
            center(
                &p,
                rect.center(),
                "Select a location within Ukraine",
                13.,
                tone().a,
            );
            if remaining > 0.18 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(remaining - 0.18));
            }
        }
        // A scale bar in kilometres at the displayed latitude.
        let pt = if self.atlas.enabled {
            p.clip_rect().right_bottom() - vec2(150., 44.)
        } else {
            pos2(899. + extra.x, 840. + extra.y)
        };
        let y = (NORTH - self.camera.at(pt).y as f64 * SPAN * 0.625).to_radians();
        let km_per_pixel = (111.32 * SPAN / y.cosh()) as f32 * uv.width() / view.width();
        let km = [
            200., 100., 50., 20., 10., 5., 2., 1., 0.5, 0.2, 0.1, 0.05, 0.02, 0.01,
        ]
        .into_iter()
        .find(|k| k / km_per_pixel <= 114.)
        .unwrap_or(0.01);
        let w = km / km_per_pixel;
        p.hline(pt.x..=pt.x + w, pt.y, (1., tone().mute));
        for x in [pt.x, pt.x + w] {
            p.vline(x, (pt.y - 4.)..=pt.y, (1., tone().mute));
        }
        mono(
            &p,
            pt.x,
            pt.y - 14.,
            if km < 1. {
                format!("{:.0} {}", km * 1000., if locale::uk() { "м" } else { "m" })
            } else {
                format!("{km} {}", if locale::uk() { "км" } else { "km" })
            },
            tone().mute,
        );
        if self.atlas.enabled {
            return uv;
        }
        let strip = attribution(extra.y);
        p.rect_filled(strip, 7, Color32::from_black_alpha(160));
        let osm = "© OpenStreetMap contributors";
        let source = p.text(
            strip.center(),
            Align2::CENTER_CENTER,
            format!("{osm} · geoBoundaries   /   Natural Earth   /   GeoNames"),
            font(11.),
            tone().mute,
        );
        let width = p
            .layout_no_wrap(osm.into(), font(11.), tone().mute)
            .size()
            .x;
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
            tone().ink,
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
    fn streets_fade_both_ways_and_reverse_without_a_jump() {
        let ctx = Context::default();
        let mut tick = 0;
        let mut frame = |scale| {
            tick += 1;
            let mut opacity = 0.;
            let _ = ctx.run(
                RawInput {
                    time: Some(tick as f64 / 60.),
                    ..Default::default()
                },
                |ctx| opacity = street_opacity(ctx, scale),
            );
            opacity
        };
        assert_eq!(frame(3.4), 0.);
        for _ in 0..10 {
            frame(3.6);
        }
        let partial = frame(3.6);
        assert!(partial > 0. && partial < 1.);
        assert!((frame(3.4) - partial).abs() < 0.15);
        for _ in 0..30 {
            frame(3.6);
        }
        assert_eq!(frame(3.6), 1.);
        for _ in 0..10 {
            frame(3.4);
        }
        let partial = frame(3.4);
        assert!(partial > 0. && partial < 1.);
        for _ in 0..30 {
            frame(3.4);
        }
        assert_eq!(frame(3.4), 0.);
        assert_eq!(frame(32.), 1.);
    }
    #[test]
    fn preview_cities_fade_in_by_zoom_group() {
        let ctx = Context::default();
        let frame = |time, zoom| {
            let mut values = [0.; 4];
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| values = city_opacities(ctx, zoom),
            );
            values
        };
        let count = |values: [f32; 4]| {
            (0..CITIES.len())
                .filter(|&i| values[city_group(i)] > 0.)
                .count()
        };
        assert_eq!(count(frame(0., 1.)), 5);
        let mut intermediate = false;
        for n in 1..=20 {
            let opacity = frame(n as f64 / 60., 1.3)[1];
            intermediate |= opacity > 0. && opacity < 1.;
        }
        assert!(intermediate);
        let first = frame(0.4, 1.3);
        assert_eq!(first[1], 1.);
        assert!(count(first) > 5 && count(first) < 28);
        for (t, z, expected) in [(1., 1.9, 28), (2., 2.8, CITIES.len()), (3., 1., 5)] {
            for n in 0..=20 {
                frame(t + n as f64 / 60., z);
            }
            assert_eq!(count(frame(t + 0.4, z)), expected);
        }
    }
    #[test]
    fn map_sensitivity_scales_wheel_without_affecting_chart_zoom() {
        let ctx = Context::default();
        let input = RawInput {
            events: vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., 80.),
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let original = zoom::wheel_factor(ui).unwrap();
                assert!(original > 1.);
                for sensitivity in [50, 100, 200] {
                    let options = Options {
                        sensitivity,
                        ..Default::default()
                    };
                    let expected = original.powf(sensitivity as f32 / 100.);
                    assert!((options.wheel(ui).unwrap() - expected).abs() < 0.0001);
                }
                assert_eq!(zoom::wheel_factor(ui), Some(original));
            });
        });
    }
    #[test]
    fn bookmark_keeps_geographic_center_across_window_sizes() {
        let mut cam = Camera {
            atlas: true,
            ..Default::default()
        };
        cam.reset(false);
        assert_eq!(cam.bookmark(false), None);
        cam.locate(Location::City(0), false, 23.);
        let [x, y, z] = cam.bookmark(false).unwrap();
        cam.resize(vec2(1750., 1010.), true);
        cam.restore([x, y, z], true);
        let [a, b, c] = cam.bookmark(true).unwrap();
        assert!((x - a).abs() < 0.00001 && (y - b).abs() < 0.00001 && (z - c).abs() < 0.001);
    }
    #[test]
    fn options_validate_saved_values_and_label_language() {
        let mut options = Options {
            language: 2,
            sensitivity: 51,
            position: Some([0., 0., -1.]),
            ..Default::default()
        };
        options.validate();
        assert_eq!(options.sensitivity, 100);
        assert_eq!(options.position, None);
        assert_eq!(options.city(0), "Київ");
        options.language = 1;
        assert_eq!(options.city(0), "Kyiv");
        options.position = Some([0.5, 0.5, 4.]);
        options.remember = false;
        options.validate();
        assert_eq!(options.position, None);
    }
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
    fn street_entry_uses_native_physical_pixels() {
        for pixel_ratio in [0.8, 1., 1.25, 1.5, 2.] {
            let mut camera = Camera {
                pixel_ratio,
                atlas: true,
                ..Default::default()
            };
            camera.streets(Location::City(22), false);
            let width = WIDTH * camera.scale() * pixel_ratio * 360. / SPAN as f32;
            let z = (width / 256.).log2().round();
            assert!((width / z.exp2() - 256.).abs() < 0.25);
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
