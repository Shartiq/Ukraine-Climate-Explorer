use crate::locale::tr;
pub use crate::palette::*;
use eframe::egui::*;
pub fn extra(ui: &Ui) -> (f32, f32) {
    let v = ui.clip_rect().size() - vec2(1440., 900.);
    (v.x.max(0.), v.y.max(0.))
}
pub fn white(a: u8) -> Color32 {
    if tone().light {
        tone().ink.gamma_multiply(a as f32 / 255.)
    } else {
        Color32::from_white_alpha(a)
    }
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub const FONT_NAMES: [&str; 4] = ["Default", "Inter", "Manrope", "Segoe UI"];

// Segoe UI stays on the user's system. Other platforms retain the bundled faces.
fn system_fonts() -> Option<&'static (FontData, FontData)> {
    static FONTS: std::sync::OnceLock<Option<(FontData, FontData)>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let root = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
            let load = |name: &str| {
                std::fs::read(root.join(name))
                    .ok()
                    .map(FontData::from_owned)
            };
            Some((load("segoeui.ttf")?, load("seguisb.ttf")?))
        })
        .as_ref()
}
pub fn font_choices() -> &'static [&'static str] {
    if system_fonts().is_some() {
        &FONT_NAMES
    } else {
        &FONT_NAMES[..3]
    }
}
pub fn apply_fonts(ctx: &Context) {
    let selected = crate::interface::options().font;
    let id = Id::new("applied-interface-font");
    if ctx.data(|d| d.get_temp::<usize>(id)) == Some(selected) {
        return;
    }
    let mut d = FontDefinitions::default();
    for (name, bytes) in [
        ("Inter", include_bytes!("../assets/inter.ttf").as_slice()),
        (
            "Manrope",
            include_bytes!("../assets/manrope.ttf").as_slice(),
        ),
        ("JetBrains", include_bytes!("../assets/mono.ttf").as_slice()),
    ] {
        d.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
    }
    if let Some((regular, bold)) = system_fonts() {
        d.font_data
            .insert("Segoe UI".into(), regular.clone().into());
        d.font_data
            .insert("Segoe Semibold".into(), bold.clone().into());
    }
    let (body, heading) = match selected {
        1 => ("Inter", "Inter"),
        2 => ("Manrope", "Manrope"),
        3 if system_fonts().is_some() => ("Segoe UI", "Segoe Semibold"),
        _ => ("Inter", "Manrope"),
    };
    let fallback = d.families[&FontFamily::Proportional].clone();
    for name in font_choices().iter().skip(1) {
        d.families.insert(
            FontFamily::Name((*name).into()),
            vec![name.to_string(), "Inter".into()],
        );
    }
    for (family, face) in [
        (FontFamily::Proportional, body),
        (FontFamily::Name("bold".into()), heading),
    ] {
        let mut names = vec![face.to_owned()];
        if face != "Inter" {
            names.push("Inter".into());
        }
        names.extend(fallback.iter().cloned());
        d.families.insert(family, names);
    }
    d.families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains".into());
    ctx.set_fonts(d);
    ctx.data_mut(|d| d.insert_temp(id, selected));
    ctx.request_repaint();
}
#[test]
fn changing_fonts_updates_metrics_and_preserves_monospace() {
    let ctx = Context::default();
    let metrics = |index| {
        let mut prefs = crate::locale::prefs();
        prefs.interface.font = index;
        crate::locale::set(prefs);
        apply_fonts(&ctx);
        let mut sizes = [0.; 3];
        let _ = ctx.run(RawInput::default(), |ctx| {
            for (i, id) in [font(14.), font(19.), FontId::monospace(11.)]
                .into_iter()
                .enumerate()
            {
                sizes[i] = ctx.fonts(|f| {
                    f.layout_no_wrap(
                        "Київ · Ukraine Climate Explorer 12.5 °C".into(),
                        id,
                        Color32::WHITE,
                    )
                    .size()
                    .x
                });
            }
        });
        sizes
    };
    let original = metrics(0);
    let inter = metrics(1);
    let manrope = metrics(2);
    assert_eq!(original[0], inter[0]);
    assert_eq!(original[1], manrope[1]);
    assert_ne!(inter[0], manrope[0]);
    for i in 1..font_choices().len() {
        assert_eq!(metrics(i)[2], original[2]);
    }
    assert_eq!(metrics(0), original);
}

pub fn fonts(ctx: &Context) {
    apply_fonts(ctx);
    let mut v = Visuals::dark();
    v.panel_fill = tone().surface;
    v.window_fill = Color32::from_rgb(24, 29, 37);
    v.selection.bg_fill = tone().a.gamma_multiply(0.35);
    v.override_text_color = Some(tone().ink);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.interact_size.y = 30.;
        s.spacing.button_padding = vec2(10., 6.);
    });
}
const BASE: [[&[u8]; 5]; 4] = [
    [
        include_bytes!("../assets/base0map.png"),
        include_bytes!("../assets/base0q0.png"),
        include_bytes!("../assets/base0q1.png"),
        include_bytes!("../assets/base0q2.png"),
        include_bytes!("../assets/base0q3.png"),
    ],
    [
        include_bytes!("../assets/base1map.png"),
        include_bytes!("../assets/base1q0.png"),
        include_bytes!("../assets/base1q1.png"),
        include_bytes!("../assets/base1q2.png"),
        include_bytes!("../assets/base1q3.png"),
    ],
    [
        include_bytes!("../assets/base2map.png"),
        include_bytes!("../assets/base2q0.png"),
        include_bytes!("../assets/base2q1.png"),
        include_bytes!("../assets/base2q2.png"),
        include_bytes!("../assets/base2q3.png"),
    ],
    [
        include_bytes!("../assets/base3map.png"),
        include_bytes!("../assets/base3q0.png"),
        include_bytes!("../assets/base3q1.png"),
        include_bytes!("../assets/base3q2.png"),
        include_bytes!("../assets/base3q3.png"),
    ],
];
const ATLAS: [[&[u8]; 7]; 4] = [
    [
        include_bytes!("../assets/atlas0map.png"),
        include_bytes!("../assets/atlas0art.png"),
        include_bytes!("../assets/atlas0mini.png"),
        include_bytes!("../assets/atlas0q0.png"),
        include_bytes!("../assets/atlas0q1.png"),
        include_bytes!("../assets/atlas0q2.png"),
        include_bytes!("../assets/atlas0q3.png"),
    ],
    [
        include_bytes!("../assets/atlas1map.png"),
        include_bytes!("../assets/atlas1art.png"),
        include_bytes!("../assets/atlas1mini.png"),
        include_bytes!("../assets/atlas1q0.png"),
        include_bytes!("../assets/atlas1q1.png"),
        include_bytes!("../assets/atlas1q2.png"),
        include_bytes!("../assets/atlas1q3.png"),
    ],
    [
        include_bytes!("../assets/atlas2map.png"),
        include_bytes!("../assets/atlas2art.png"),
        include_bytes!("../assets/atlas2mini.png"),
        include_bytes!("../assets/atlas2q0.png"),
        include_bytes!("../assets/atlas2q1.png"),
        include_bytes!("../assets/atlas2q2.png"),
        include_bytes!("../assets/atlas2q3.png"),
    ],
    [
        include_bytes!("../assets/atlas3map.png"),
        include_bytes!("../assets/atlas3art.png"),
        include_bytes!("../assets/atlas3mini.png"),
        include_bytes!("../assets/atlas3q0.png"),
        include_bytes!("../assets/atlas3q1.png"),
        include_bytes!("../assets/atlas3q2.png"),
        include_bytes!("../assets/atlas3q3.png"),
    ],
];
fn decode_image(bytes: &[u8]) -> ColorImage {
    let im = image::load_from_memory(bytes).unwrap().into_rgba8();
    ColorImage::from_rgba_unmultiplied([im.width() as _, im.height() as _], &im)
}

// Start one decoder with the app. Creating the first OS thread on a theme
// click can stall the render loop even when the actual decode is asynchronous.
type DecodeRequest = (&'static [u8], std::sync::mpsc::Sender<ColorImage>);
fn image_decoder() -> std::sync::mpsc::Sender<DecodeRequest> {
    let (tx, rx) = std::sync::mpsc::channel::<DecodeRequest>();
    std::thread::spawn(move || {
        for (bytes, reply) in rx {
            let _ = reply.send(decode_image(bytes));
        }
    });
    tx
}
#[derive(Default)]
struct LazyTexture {
    texture: std::cell::OnceCell<TextureHandle>,
    decoded: std::cell::Cell<Option<std::sync::mpsc::Receiver<ColorImage>>>,
}
impl LazyTexture {
    fn prepare(&mut self, decoder: &std::sync::mpsc::Sender<DecodeRequest>, bytes: &'static [u8]) {
        if self.texture.get().is_none() && self.decoded.get_mut().is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            if decoder.send((bytes, tx)).is_ok() {
                self.decoded.set(Some(rx));
            }
        }
    }
    fn id(&self, ctx: &Context, bytes: &[u8], name: &str) -> TextureId {
        self.texture
            .get_or_init(|| {
                let image = self
                    .decoded
                    .take()
                    .and_then(|job| job.recv().ok())
                    .unwrap_or_else(|| decode_image(bytes));
                ctx.load_texture(name, image, TextureOptions::LINEAR)
            })
            .id()
    }
}
// The four selectors already need every thumbnail. Keep one copy per
// palette and never decode full-size PNGs on the settings render path.
#[derive(Default)]
struct PaletteImages {
    mini: std::cell::OnceCell<TextureHandle>,
    overview: LazyTexture,
    base: LazyTexture,
    illustration: LazyTexture,
}

pub struct Art {
    images: [PaletteImages; 4],
    decoder: std::sync::mpsc::Sender<DecodeRequest>,
    pub theme_id: usize,
    detail: Option<std::sync::mpsc::Receiver<ColorImage>>,
    tiles: Vec<TextureHandle>,
    tiles_borders: bool,
    blur: TextureHandle,
    icons: TextureHandle,
    pub logo: TextureHandle,
    pub app_icon: TextureHandle,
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

    pub fn tiles_for(&self, borders: bool) -> Option<&[TextureHandle]> {
        self.tiles().filter(|_| self.tiles_borders == borders)
    }

    // Keep the overview visible while the four high-resolution quadrants decode.
    // Upload at most one quadrant per frame, even if the worker finishes early.
    pub fn prepare_detail(&mut self, ctx: &Context) {
        let borders = crate::locale::prefs().map.borders;
        if borders != self.tiles_borders {
            self.tiles_borders = borders;
            self.tiles.clear();
            self.detail = None;
        }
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
        let theme = self.theme_id;
        std::thread::spawn(move || {
            let quadrants = if borders {
                &ATLAS[theme][3..]
            } else {
                &BASE[theme][1..]
            };
            for png in quadrants {
                let im = image::load_from_memory(png).unwrap().into_rgb8();
                let image = ColorImage::from_rgb([im.width() as usize, im.height() as usize], &im);
                if tx.send(image).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn mini(&self, ctx: &Context, index: usize) -> TextureId {
        self.images[index]
            .mini
            .get_or_init(|| {
                ctx.load_texture(
                    "mini",
                    decode_image(ATLAS[index][2]),
                    TextureOptions::LINEAR,
                )
            })
            .id()
    }
    pub fn map_layer(&self, ctx: &Context, borders: bool) -> TextureId {
        if borders {
            self.map(ctx)
        } else {
            self.images[self.theme_id]
                .base
                .id(ctx, BASE[self.theme_id][0], "map-no-regions")
        }
    }
    pub fn map(&self, ctx: &Context) -> TextureId {
        self.images[self.theme_id]
            .overview
            .id(ctx, ATLAS[self.theme_id][0], "overview")
    }
    pub fn illustration(&self, ctx: &Context) -> TextureId {
        self.images[self.theme_id]
            .illustration
            .id(ctx, ATLAS[self.theme_id][1], "illustration")
    }
    pub fn recolor(&mut self) {
        if self.theme_id != palette() {
            // Decode previously visited views off-thread, but defer the GPU
            // upload until the view is actually drawn.
            let i = palette();
            if self
                .images
                .iter()
                .any(|p| p.overview.texture.get().is_some())
            {
                self.images[i].overview.prepare(&self.decoder, ATLAS[i][0]);
            }
            if self
                .images
                .iter()
                .any(|p| p.illustration.texture.get().is_some())
            {
                self.images[i]
                    .illustration
                    .prepare(&self.decoder, ATLAS[i][1]);
            }
            self.theme_id = i;
            self.tiles.clear();
            self.detail = None;
        }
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
            theme_id: palette(),
            images: Default::default(),
            decoder: image_decoder(),
            detail: None,
            tiles: Default::default(),
            tiles_borders: true,
            blur: tex!("blur"),
            icons: tex!("icons"),
            logo: tex!("logo"),
            app_icon: tex!("uce"),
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
        self.preview_icon(&self.p, i, c, size, color);
    }
    pub fn preview_icon(&self, p: &Painter, i: usize, c: Pos2, size: f32, color: Color32) {
        p.image(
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
        self.p.add(
            epaint::RectShape::filled(
                b.translate(vec2(0., 4.)),
                10,
                Color32::from_black_alpha(if tone().light { 30 } else { 80 }),
            )
            .with_blur_width(15.),
        );
        self.p.rect(
            b,
            10,
            tone().surface,
            (1., tone().edge.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );
    }
    pub fn button(
        &self,
        ui: &mut Ui,
        b: Rect,
        icon: Option<usize>,
        label: &str,
        kind: Kind,
    ) -> bool {
        let label = tr(label);
        let b = if !label.is_empty()
            && (36. ..=44.).contains(&b.height())
            && !matches!(kind, Kind::Plain)
        {
            b.expand2(vec2(0., 3. * crate::interface::density()))
        } else {
            b
        };
        let res = hit(ui, b);
        if label.is_empty()
            && let Some(hint) = match icon {
                Some(1) => Some("Swap locations"),
                Some(3) => Some(if self.uv.is_some() {
                    "Save location"
                } else {
                    "Save study"
                }),
                Some(4) => Some("List view"),
                Some(6) => Some("Zoom in"),
                Some(7) => Some("Zoom out"),
                Some(8) => Some("Remove from saved"),
                Some(12) => Some("Reset zoom"),
                Some(18) => Some("Grid view"),
                _ => None,
            }
        {
            crate::hover_hint(ui, &res, hint);
        }
        let press = ui.ctx().animate_bool_with_time(
            res.id.with("press"),
            res.is_pointer_button_down_on(),
            crate::interface::duration(0.12),
        );
        let b = b.shrink(crate::interface::travel(press));
        let (shape, ink) = control(&self.p, b, &res, kind, false);
        self.p.add(shape);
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
pub const CONTROL_RADIUS: u8 = 7;
/// Shared geometry, interaction and focus treatment for actions and fields.
pub fn control(
    p: &Painter,
    b: Rect,
    res: &Response,
    kind: Kind,
    active: bool,
) -> (epaint::RectShape, Color32) {
    let t = tone();
    let hover = p.ctx().animate_bool_with_time(
        res.id.with("over-control"),
        res.hovered(),
        crate::interface::duration(0.15),
    );
    let focus = p.ctx().animate_bool_with_time(
        res.id.with("focus-control"),
        active || res.has_focus(),
        crate::interface::duration(0.16),
    );
    let edge = t
        .edge
        .gamma_multiply(0.65 + 0.3 * hover)
        .lerp_to_gamma(t.tab, focus);
    let (fill, stroke, ink) = match kind {
        Kind::Gold => (
            t.button.lerp_to_gamma(t.btntext, 0.07 * hover),
            t.btntext.gamma_multiply(0.6 * focus),
            t.btntext,
        ),
        Kind::Normal => (
            t.surface.lerp_to_gamma(t.tab, 0.07 * hover + 0.035 * focus),
            edge,
            t.ink,
        ),
        Kind::Plain => (
            t.tab.gamma_multiply(0.08 * hover + 0.04 * focus),
            t.tab.gamma_multiply(0.6 * focus),
            t.ink,
        ),
        Kind::Active => (
            t.tab.gamma_multiply(0.10 + 0.05 * hover),
            t.tab.gamma_multiply(0.48 + 0.4 * focus),
            t.tab,
        ),
    };
    (
        epaint::RectShape::new(b, CONTROL_RADIUS, fill, (1., stroke), StrokeKind::Inside),
        ink,
    )
}
pub fn chevron(p: &Painter, res: &Response, b: Rect, open: bool) {
    let progress = p.ctx().animate_bool_with_time(
        res.id.with("arrow"),
        open,
        crate::interface::duration(0.18),
    );
    let rotation = emath::Rot2::from_angle(std::f32::consts::PI * progress);
    let points = [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)]
        .map(|v| b.right_center() - vec2(15., 0.) + rotation * v);
    p.add(Shape::line(
        points.to_vec(),
        (1.4, tone().mute.lerp_to_gamma(tone().tab, progress)),
    ));
}
pub fn hit(ui: &mut Ui, b: Rect) -> Response {
    let id = ui.auto_id_with("control");
    ui.skip_ahead_auto_ids(1);
    ui.interact(b, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn card(p: &Painter, b: Rect) {
    p.rect(b, 12, tone().paper, (1., white(30)), StrokeKind::Inside);
}
pub fn font(size: f32) -> FontId {
    if size >= 16. {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        tr(&s.to_string()),
        font(size),
        c,
    );
}
pub fn center(p: &Painter, pt: Pos2, s: impl ToString, size: f32, c: Color32) {
    p.text(pt, Align2::CENTER_CENTER, tr(&s.to_string()), font(size), c);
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
            color: tone().soft,
            extra_letter_spacing: 0.8,
            ..Default::default()
        },
    );
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos2(x, y - h / 2.), g, tone().soft);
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
            crate::interface::duration(0.16),
        );
        if hover > 0. {
            p.rect_filled(a, 8, white(13).gamma_multiply(hover));
        }
    }
    let id = segment_id(ui, labels);
    let at = ui
        .ctx()
        .animate_value_with_time(id, *index as f32, crate::interface::duration(0.19));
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
            if *index == i { tone().ink } else { tone().mute },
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

pub fn loading_indicator(ctx: &Context, anchor: Pos2, time: f32, strength: f32) {
    let mut p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("loading")));
    p.set_opacity(strength);
    let time = crate::interface::travel(time * crate::interface::speed());
    let pos = anchor + vec2(0., crate::interface::travel((1. - strength) * 14.));
    let b = Rect::from_center_size(pos, vec2(265., 50.));
    p.add(epaint::RectShape::filled(b, 18, Color32::from_black_alpha(155)).with_blur_width(26.));
    p.rect(b, 16, tone().surface, (1., white(55)), StrokeKind::Inside);
    for i in 0..5 {
        let h = 4. + 13. * (0.5 + 0.5 * (time * 7. - i as f32 * 0.88).sin());
        let x = b.left() + 20. + i as f32 * 5.;
        p.rect_filled(r(x, pos.y - h / 2., 3., h), 2, tone().a);
    }
    text(
        &p,
        b.left() + 56.,
        pos.y,
        "Loading NASA POWER data…",
        13.,
        tone().ink,
    );
    let x = b.left() + 20. + (b.width() - 80.) * (0.5 + 0.5 * (time * 3.).sin());
    p.rect_filled(r(x, b.bottom() - 3., 40., 2.), 1, tone().a);
    if !crate::interface::options().reduced {
        ctx.request_repaint();
    }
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
    assert!(art.tiles_for(true).is_some());
    assert!(art.tiles_for(false).is_none());
    assert!(art.tiles.iter().all(|t| t.size() == [2048, 1280]));
}

#[test]
fn palette_switch_reuses_maps_and_skips_unvisited_views() {
    let ctx = Context::default();
    activate(0, &ctx);
    let mut art = Art::new(&ctx);
    let first = art.map(&ctx);
    let thumb = art.mini(&ctx, 2);
    activate(2, &ctx);
    art.recolor();
    assert_eq!(art.mini(&ctx, art.theme_id), thumb);
    assert_ne!(art.map(&ctx), first);
    activate(0, &ctx);
    art.recolor();
    assert_eq!(art.map(&ctx), first);
    assert!(
        art.images
            .iter()
            .all(|p| p.illustration.texture.get().is_none())
    );
}
