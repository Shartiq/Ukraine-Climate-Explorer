use eframe::egui::*;
pub const BG: Color32 = Color32::from_rgb(10, 13, 18);
pub const FG: Color32 = Color32::from_rgb(238, 241, 248);
pub const MID: Color32 = Color32::from_rgb(164, 175, 193);
pub const DIM: Color32 = Color32::from_rgb(130, 143, 163);
pub const GOLD: Color32 = Color32::from_rgb(232, 180, 58);
pub const CYAN: Color32 = Color32::from_rgb(91, 210, 233);
pub const GREEN: Color32 = Color32::from_rgb(61, 213, 153);
pub const ORANGE: Color32 = Color32::from_rgb(255, 146, 56);
pub const BLUE: Color32 = Color32::from_rgb(94, 163, 255);
pub const COLORS: [Color32; 2] = [GOLD, CYAN];
pub fn extra(ui: &Ui) -> (f32, f32) {
    let v = ui.clip_rect().size() - vec2(1440., 900.);
    (v.x.max(0.), v.y.max(0.))
}
pub fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn fonts(ctx: &Context) {
    let mut d = FontDefinitions::default();
    for (name, bytes, family) in [
        (
            "Inter",
            include_bytes!("../assets/inter.ttf").as_slice(),
            FontFamily::Proportional,
        ),
        (
            "Manrope",
            include_bytes!("../assets/manrope.ttf").as_slice(),
            FontFamily::Name("bold".into()),
        ),
        (
            "JetBrains",
            include_bytes!("../assets/mono.ttf").as_slice(),
            FontFamily::Monospace,
        ),
    ] {
        d.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        d.families.entry(family).or_default().insert(0, name.into());
    }
    ctx.set_fonts(d);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(24, 29, 37);
    v.selection.bg_fill = GOLD.gamma_multiply(0.35);
    v.override_text_color = Some(FG);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.interact_size.y = 30.;
        s.spacing.button_padding = vec2(10., 6.);
    });
}
pub struct Art {
    pub map: TextureHandle,
    detail: Option<std::sync::mpsc::Receiver<ColorImage>>,
    tiles: Vec<TextureHandle>,
    blur: TextureHandle,
    icons: TextureHandle,
    pub logo: TextureHandle,
    pub empty: TextureHandle,
    side: TextureHandle,
    chart: TextureHandle,
    range: TextureHandle,
    dashboard: TextureHandle,
    summary: TextureHandle,
    library: TextureHandle,
}
impl Art {
    pub fn tiles(&self) -> Option<&[TextureHandle]> {
        (self.tiles.len() == 4).then_some(&self.tiles)
    }

    // Keep the overview visible while the four high-resolution quadrants decode.
    // Upload at most one quadrant per frame, even if the worker finishes early.
    pub fn prepare_detail(&mut self, ctx: &Context) {
        if self.tiles().is_some() {
            return;
        }
        if let Some(rx) = &self.detail {
            if let Ok(image) = rx.try_recv() {
                let name = format!("ukraine-{}", self.tiles.len());
                self.tiles
                    .push(ctx.load_texture(name, image, TextureOptions::LINEAR));
                if self.tiles().is_some() {
                    self.detail = None;
                }
                ctx.request_repaint();
            }
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.detail = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let bytes: [&[u8]; 4] = [
                include_bytes!("../assets/ua0.png"),
                include_bytes!("../assets/ua1.png"),
                include_bytes!("../assets/ua2.png"),
                include_bytes!("../assets/ua3.png"),
            ];
            for png in bytes {
                let im = image::load_from_memory(png).unwrap().into_rgb8();
                let image = ColorImage::from_rgb([im.width() as usize, im.height() as usize], &im);
                if tx.send(image).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn new(ctx: &Context) -> Self {
        macro_rules! tex {
            ($n:literal) => {{
                let mut im =
                    image::load_from_memory(include_bytes!(concat!("../assets/", $n, ".png")))
                        .unwrap()
                        .into_rgba8();
                for px in im.pixels_mut() {
                    let a = px[3] as u16;
                    for channel in &mut px.0[..3] {
                        *channel = ((*channel as u16 * a + 127) / 255) as u8;
                    }
                }
                ctx.load_texture(
                    $n,
                    ColorImage::from_rgba_premultiplied([im.width() as _, im.height() as _], &im),
                    TextureOptions::LINEAR,
                )
            }};
        }
        Self {
            map: tex!("map"),
            detail: None,
            tiles: Default::default(),
            blur: tex!("blur"),
            icons: tex!("icons"),
            logo: tex!("logo"),
            empty: tex!("empty"),
            side: tex!("side"),
            chart: tex!("chart"),
            range: tex!("range"),
            dashboard: tex!("dashboard"),
            summary: tex!("summary"),
            library: tex!("library"),
        }
    }
}
pub struct Canvas<'a> {
    pub p: Painter,
    pub art: &'a Art,
    pub uv: Option<Rect>,
    pub street_blur: Option<TextureId>,
}
impl Canvas<'_> {
    pub fn icon(&self, i: usize, c: Pos2, size: f32, color: Color32) {
        self.p.image(
            self.art.icons.id(),
            Rect::from_center_size(c, Vec2::splat(size)),
            r(i as f32 / 27., 0., 1. / 27., 1.),
            color,
        );
    }
    pub fn glass(&self, b: Rect) {
        let radius = 16;
        self.p.add(
            epaint::RectShape::filled(
                b.translate(vec2(0., 9.)),
                radius,
                Color32::from_black_alpha(80),
            )
            .with_blur_width(28.),
        );
        if let Some(uv) = self.uv {
            let (tex, uv, tint) = if let Some(tex) = self.street_blur {
                (
                    tex,
                    r(0., 0., 1., 1.),
                    Color32::from_rgba_premultiplied(115, 122, 141, 221),
                )
            } else {
                (
                    self.art.blur.id(),
                    uv,
                    Color32::from_rgba_premultiplied(160, 165, 174, 212),
                )
            };
            let point = |q: Pos2| {
                uv.min + uv.size() * (q - self.p.clip_rect().min) / self.p.clip_rect().size()
            };
            self.p.add(
                epaint::RectShape::filled(b, radius, tint)
                    .with_texture(tex, Rect::from_min_max(point(b.min), point(b.max))),
            );
        }
        if self.uv.is_some() {
            self.p
                .rect_filled(b, radius, Color32::from_rgba_premultiplied(5, 7, 10, 68));
        }
        self.p.rect_filled(b, radius, white(13));
        self.p.hline(
            (b.left() + 16.)..=b.right() - 16.,
            b.top() + 1.,
            (1., white(26)),
        );
        let sheen = if let Some(pt) = self.p.ctx().pointer_hover_pos() {
            let pt = self
                .p
                .ctx()
                .layer_transform_from_global(self.p.layer_id())
                .map_or(pt, |t| t * pt);
            (1. - pt.distance(b.center()) / b.width().max(240.)).clamp(0., 1.)
        } else {
            0.
        };
        self.p.rect_stroke(
            b.shrink(1.),
            radius,
            (1., white((6. + sheen * 11.) as u8)),
            StrokeKind::Inside,
        );
        let glow = match b.width() as i32 {
            93 => Some(&self.art.side),
            500 => Some(&self.art.chart),
            360 => Some(&self.art.range),
            875.. if b.left() == 533. => Some(&self.art.dashboard),
            308 => Some(&self.art.summary),
            1259.. if b.height() > 200. => Some(&self.art.library),
            _ => None,
        };
        if let Some(tex) = glow {
            self.p.add(
                epaint::RectShape::filled(b, radius, Color32::WHITE).with_texture(
                    tex.id(),
                    r(0., 0., 1., (b.height() / tex.size()[1] as f32).min(1.)),
                ),
            );
        }
        self.p
            .rect_stroke(b, radius, (1., white(39)), StrokeKind::Inside);
    }
    pub fn dropdown_glass(&self, b: Rect) {
        self.p
            .rect_filled(b, 15, Color32::from_rgba_unmultiplied(12, 16, 23, 225));
        self.glass(b);
        self.p.add(
            epaint::RectShape::filled(b, 15, Color32::WHITE.gamma_multiply(0.78))
                .with_texture(self.art.range.id(), r(0., 0., 1., 1.)),
        );
        self.p
            .rect_stroke(b, 15, (1., white(34)), StrokeKind::Inside);
    }
    pub fn button(
        &self,
        ui: &mut Ui,
        b: Rect,
        icon: Option<usize>,
        label: &str,
        kind: Kind,
    ) -> bool {
        let res = hit(ui, b);
        let hover = res.hovered();
        let anim =
            ui.ctx()
                .animate_bool_with_time(res.id.with("shine"), hover || res.has_focus(), 0.18);
        let golden = matches!(kind, Kind::Active | Kind::Gold);
        let lit = ui.ctx().animate_bool_with_time(
            res.id.with(("gold", b.left() as i32, b.top() as i32)),
            golden,
            0.22,
        );
        if lit > 0. || anim > 0. {
            let tint = if golden || lit > 0. { GOLD } else { CYAN };
            let a = if matches!(kind, Kind::Gold) {
                0.22
            } else {
                0.14
            };
            self.p.add(
                epaint::RectShape::filled(
                    b.shrink(1.).translate(vec2(0., 2.)),
                    12,
                    tint.gamma_multiply(a * lit + 0.09 * anim),
                )
                .with_blur_width(22. + anim * 6.),
            );
        }
        let press = ui.ctx().animate_bool_with_time(
            res.id.with("press"),
            res.is_pointer_button_down_on(),
            0.12,
        );
        let b = b.shrink(1.5 * press);
        let (fill, border, ink) = match kind {
            Kind::Gold => (GOLD, Color32::TRANSPARENT, BG),
            Kind::Active => (GOLD.gamma_multiply(0.13), GOLD.gamma_multiply(0.57), GOLD),
            Kind::Plain => (Color32::TRANSPARENT, Color32::TRANSPARENT, FG),
            Kind::Normal => (white(15), white(32), FG),
        };
        let rad = if b.height() <= 32. { 8 } else { 12 };
        self.p.rect(b, rad, fill, (1., border), StrokeKind::Inside);
        if golden {
            self.p.hline(
                (b.left() + rad as f32)..=(b.right() - rad as f32),
                b.top() + 1.,
                (1., white(42)),
            );
        }
        if anim > 0. {
            self.p.rect_filled(b, rad, white((20. * anim) as u8));
        }
        let w = if label.is_empty() {
            0.
        } else {
            self.p
                .layout_no_wrap(label.to_owned(), font(13.), ink)
                .size()
                .x
                + 8.
        };
        if let Some(i) = icon {
            self.icon(
                i,
                b.center() - vec2(w * 0.5, 0.),
                if b.height() > 50. { 32. } else { 16. },
                ink,
            );
        }
        if !label.is_empty() {
            center(
                &self.p,
                b.center() + vec2(if icon.is_some() { 12. } else { 0. }, 0.),
                label,
                13.,
                ink,
            );
        }
        res.clicked()
    }
}
#[derive(Clone, Copy)]
pub enum Kind {
    Gold,
    Normal,
    Active,
    Plain,
}
pub fn hit(ui: &mut Ui, b: Rect) -> Response {
    let id = ui.auto_id_with("control");
    ui.skip_ahead_auto_ids(1);
    ui.interact(b, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn card(p: &Painter, b: Rect) {
    p.rect(
        b,
        12,
        Color32::from_rgba_premultiplied(11, 14, 19, 147),
        (1., white(30)),
        StrokeKind::Inside,
    );
}
pub fn font(size: f32) -> FontId {
    if size >= 16. {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s, font(size), c);
}
pub fn center(p: &Painter, pt: Pos2, s: impl ToString, size: f32, c: Color32) {
    p.text(pt, Align2::CENTER_CENTER, s, font(size), c);
}
pub fn mono(p: &Painter, x: f32, y: f32, s: impl ToString, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s,
        FontId::monospace(11.),
        c,
    );
}
pub fn right(p: &Painter, x: f32, y: f32, s: impl ToString, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::RIGHT_CENTER,
        s,
        FontId::monospace(11.),
        c,
    );
}
pub fn cap(p: &Painter, x: f32, y: f32, s: &str) {
    let mut job = eframe::egui::text::LayoutJob::default();
    job.append(
        &s.to_uppercase(),
        0.,
        TextFormat {
            font_id: FontId::new(11., FontFamily::Name("bold".into())),
            color: DIM,
            extra_letter_spacing: 0.8,
            ..Default::default()
        },
    );
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos2(x, y - h / 2.), g, DIM);
}
pub fn line(p: &Painter, x: f32, y: f32, w: f32) {
    p.hline(x..=x + w, y, (1., white(24)));
}
pub fn dot(p: &Painter, x: f32, y: f32, c: Color32) {
    p.circle_filled(pos2(x, y), 4., c);
}
pub fn segment_rect(b: Rect, count: usize, i: usize) -> Rect {
    let w = (b.width() - 8.) / count as f32;
    r(b.left() + 4. + w * i as f32, b.top() + 4., w - 2., 32.)
}
fn segment_id(ui: &Ui, labels: &[&str]) -> Id {
    ui.make_persistent_id(("segment", labels[0]))
}

pub fn reset_segments(ui: &Ui, labels: &[&str], index: usize) {
    ui.ctx()
        .animate_value_with_time(segment_id(ui, labels), index as f32, 0.);
}

pub fn segments(ui: &mut Ui, b: Rect, labels: &[&str], index: &mut usize) -> bool {
    let mut clicked = false;
    let p = ui.painter().clone();
    p.rect_filled(b, 8, white(10));
    let w = (b.width() - 8.) / labels.len() as f32;
    let slot = |i: f32| r(b.left() + 4. + w * i, b.top() + 4., w - 2., 32.);
    for i in 0..labels.len() {
        let a = slot(i as f32);
        let res = hit(ui, a);
        if res.clicked() {
            clicked = true;
            *index = i;
        }
        let hover = ui.ctx().animate_bool_with_time(
            res.id.with("segment-hover"),
            res.hovered() && *index != i,
            0.16,
        );
        if hover > 0. {
            p.rect_filled(a, 8, white(13).gamma_multiply(hover));
        }
    }
    let id = segment_id(ui, labels);
    let at = ui.ctx().animate_value_with_time(id, *index as f32, 0.19);
    let thumb = slot(at);
    p.rect(thumb, 8, white(30), (1., white(47)), StrokeKind::Inside);
    p.hline(
        (thumb.left() + 8.)..=thumb.right() - 8.,
        thumb.top() + 1.,
        (1., white(21)),
    );
    for (i, label) in labels.iter().enumerate() {
        center(
            &p,
            slot(i as f32).center(),
            label,
            13.,
            if *index == i { FG } else { MID },
        );
    }
    clicked
}

// Monotone cubic tangents keep each interval within its measured endpoints.
pub fn curve(p: &Painter, points: &[Pos2], color: Color32) {
    if points.len() < 2 {
        return;
    }
    let slopes: Vec<_> = points
        .windows(2)
        .map(|pair| {
            let v = pair[1] - pair[0];
            v.y / v.x
        })
        .collect();
    let tangent = |i: usize| {
        if i == 0 {
            return slopes[0];
        }
        if i == slopes.len() {
            return slopes[i - 1];
        }
        let (a, b) = (slopes[i - 1], slopes[i]);
        if a * b <= 0. {
            0.
        } else {
            2. * a * b / (a + b)
        }
    };
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let dx = (b.x - a.x) / 3.;
        p.add(epaint::CubicBezierShape::from_points_stroke(
            [
                a,
                a + vec2(dx, dx * tangent(i)),
                b - vec2(dx, dx * tangent(i + 1)),
                b,
            ],
            false,
            Color32::TRANSPARENT,
            Stroke::new(2_f32, color),
        ));
    }
}

pub fn loading_indicator(ctx: &Context, anchor: Pos2, time: f32, strength: f32, loading: bool) {
    let mut p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("loading")));
    p.set_opacity(strength);
    let pos = anchor + vec2(0., (1. - strength) * 14.);
    let b = Rect::from_center_size(pos, vec2(265., 50.));
    p.add(epaint::RectShape::filled(b, 18, Color32::from_black_alpha(155)).with_blur_width(26.));
    p.rect(
        b,
        16,
        Color32::from_rgb(24, 31, 43),
        (1., white(55)),
        StrokeKind::Inside,
    );
    for i in 0..5 {
        let h = 4. + 13. * (0.5 + 0.5 * (time * 7. - i as f32 * 0.88).sin());
        let x = b.left() + 20. + i as f32 * 5.;
        p.rect_filled(r(x, pos.y - h / 2., 3., h), 2, GOLD);
    }
    text(
        &p,
        b.left() + 56.,
        pos.y,
        if loading {
            "Loading NASA POWER data…"
        } else {
            "NASA POWER"
        },
        13.,
        FG,
    );
    let x = b.left() + 20. + (b.width() - 80.) * (0.5 + 0.5 * (time * 3.).sin());
    p.rect_filled(r(x, b.bottom() - 3., 40., 2.), 1, GOLD);
    ctx.request_repaint();
}

#[cfg(test)]
#[test]
fn detailed_map_loads_once_at_full_resolution() {
    let ctx = Context::default();
    let mut art = Art::new(&ctx);
    let start = std::time::Instant::now();
    assert!(art.tiles().is_none());
    while art.tiles().is_none() {
        let previous = art.tiles.len();
        art.prepare_detail(&ctx);
        assert!(art.tiles.len() <= previous + 1);
        assert!(start.elapsed().as_secs() < 20);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    art.prepare_detail(&ctx);
    assert!(art.detail.is_none());
    assert_eq!(art.tiles.len(), 4);
    assert!(art.tiles.iter().all(|t| t.size() == [2048, 1280]));
}
