use super::*;
use crate::atlas::end;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    Bug,
    Idea,
    Review,
}

impl Topic {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bug => "Report a bug",
            Self::Idea => "Suggest a feature",
            Self::Review => "Leave feedback",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Bug => "What did you do? What happened instead of what you expected?",
            Self::Review => "What worked well? What could be better?",
            Self::Idea => "What would you like to do? How would this change help?",
        }
    }
    pub fn icon(self, p: &Painter, at: Pos2, ink: Color32) {
        let pen = Stroke::new(1.5_f32, ink);
        let pt = |x, y| at + vec2(x, y);
        match self {
            Self::Bug => {
                p.rect_stroke(
                    Rect::from_center_size(pt(0., 1.), vec2(9., 12.)),
                    5,
                    pen,
                    StrokeKind::Middle,
                );
                for side in [-1., 1.] {
                    for y in [-3., 1., 5.] {
                        p.line_segment([pt(4. * side, y), pt(7. * side, y + (y - 1.) * 0.3)], pen);
                    }
                    p.line_segment([pt(2. * side, -5.), pt(4. * side, -7.)], pen);
                }
                p.line_segment([pt(-4., -1.), pt(4., -1.)], pen);
                p.line_segment([pt(0., 1.), pt(0., 6.)], pen);
            }
            Self::Review => {
                p.rect_stroke(
                    Rect::from_center_size(pt(0., -1.), vec2(15., 11.)),
                    3,
                    pen,
                    StrokeKind::Middle,
                );
                p.line_segment([pt(-2., 4.5), pt(-5., 7.5)], pen);
                for x in [-3.5, 0., 3.5] {
                    p.circle_filled(pt(x, -1.), 1., ink);
                }
            }
            Self::Idea => {
                p.circle_stroke(pt(0., -2.), 5.5, pen);
                for y in [5., 7.5] {
                    p.line_segment([pt(-2.5, y), pt(2.5, y)], pen);
                }
            }
        }
    }
}

impl State {
    pub fn feedback_page(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32) {
        let p = &c.p;
        let t = tone();
        let mut fx = Motion::new(self, p);
        let width = (right - x) * 0.56;
        let side = x + width + 56.;
        fx.panel(0., vec2(0., 5.));
        text(p, x, 206., "How can we help?", 24., t.ink);
        text(p, x, 245., "Choose a topic to start a draft.", 15., t.mute);
        for (i, topic) in [Topic::Bug, Topic::Idea, Topic::Review]
            .into_iter()
            .enumerate()
        {
            fx.panel(35. + i as f32 * 38., vec2(0., 6.));
            let b = r(x, 284. + i as f32 * 108., width, 92.);
            let res = hit(ui, b);
            let (shape, ink) = control(p, b, &res, Kind::Normal, false);
            p.add(shape);
            let at = b.left_center() + vec2(40., 0.);
            p.circle_filled(at, 21., t.tab.gamma_multiply(0.12));
            topic.icon(p, at, t.tab);
            text(p, x + 80., at.y - 13., topic.label(), 17., ink);
            let draft = &self.drafts[i];
            let resume = !draft.title.is_empty() || !draft.body.is_empty();
            #[cfg(windows)]
            let resume = resume || draft.shot.is_some();
            let hint = if resume {
                "Resume draft"
            } else {
                match topic {
                    Topic::Bug => "Something isn’t working as expected.",
                    Topic::Idea => "Suggest a tool or an improvement.",
                    Topic::Review => "Share your experience with Atlas.",
                }
            };
            text(
                p,
                x + 80.,
                at.y + 14.,
                hint,
                14.,
                if resume { t.tab } else { t.mute },
            );
            let hover = ui.ctx().animate_bool_with_time(
                res.id.with("arrow-slide"),
                res.hovered() || res.has_focus(),
                interface::duration(0.16),
            );
            let a = b.right_center() - vec2(28. - interface::travel(4. * hover), 0.);
            p.add(Shape::line(
                vec![a - vec2(3., 5.), a + vec2(2., 0.), a + vec2(-3., 5.)],
                Stroke::new(1.6_f32, t.tab),
            ));
            if res.clicked() {
                self.message = Some(Notice::Feedback(Form::new(topic, &mut self.drafts)));
            }
        }
        fx.panel(95., vec2(0., 5.));
        text(p, side, 209., "Before posting", 19., t.ink);
        let mut y = 246.;
        for (i, note) in [
            "Describe the issue or idea. For bugs, Atlas includes the app and OS versions.",
            "Check your text and screenshot for personal details. GitHub issues are public.",
            "Sign in to GitHub, review your draft and publish it there.",
        ]
        .into_iter()
        .enumerate()
        {
            p.circle_filled(pos2(side + 13., y + 11.), 13., t.tab.gamma_multiply(0.12));
            p.text(
                pos2(side + 13., y + 11.),
                Align2::CENTER_CENTER,
                i + 1,
                font(13.),
                t.tab,
            );
            let g = p.layout(tr(note).to_owned(), font(15.), t.mute, right - side - 42.);
            let h = g.size().y;
            p.galley(pos2(side + 42., y + 1.), g, t.mute);
            y += h.max(34.) + 25.;
        }
        line(p, side, y + 4., right - side);
        if c.button(
            ui,
            r(side, y + 29., right - side, 42.),
            Some(24),
            "Browse GitHub issues",
            Kind::Normal,
        ) {
            external(ui.ctx(), &format!("{REPO}/issues"));
        }
        fx.finish();
    }
}

fn system_info() -> String {
    static INFO: LazyLock<String> = LazyLock::new(|| {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Registry::{
                HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
            };
            let mut buf = [0u16; 32];
            let mut len = std::mem::size_of_val(&buf) as u32;
            // SAFETY: the output size is in bytes and the key/value strings are nul-terminated.
            let status = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    windows_sys::w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                    windows_sys::w!("CurrentBuildNumber"),
                    RRF_RT_REG_SZ,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr().cast(),
                    &mut len,
                )
            };
            if status == 0
                && let Ok(build) = String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .parse::<u32>()
            {
                return format!("{} · {}", platform(), build);
            }
        }
        platform()
    });
    format!("UCE Atlas {} · {}", env!("CARGO_PKG_VERSION"), *INFO)
}

#[cfg(windows)]
struct Screenshot {
    pixels: ColorImage,
    preview: TextureHandle,
}

#[cfg(windows)]
fn read_png(path: &std::path::Path) -> Option<ColorImage> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    let mut reader =
        image::ImageReader::with_format(std::io::BufReader::new(file), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    use image::ImageDecoder;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > 16_000_000 {
        return None;
    }
    let image = image::DynamicImage::from_decoder(decoder)
        .ok()?
        .into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &image,
    ))
}

#[derive(Default)]
pub struct Draft {
    title: String,
    body: String,
    #[cfg(windows)]
    shot: Option<Box<Screenshot>>,
}

pub struct Form {
    pub topic: Topic,
    draft: Draft,
    closing: bool,
    focus: bool,
    copied: bool,
    invalid: bool,
    #[cfg(windows)]
    pick: bool,
    #[cfg(windows)]
    loading: Option<Receiver<Option<ColorImage>>>,
    #[cfg(windows)]
    failed: bool,
    #[cfg(windows)]
    image_copied: bool,
}

impl Form {
    pub fn new(topic: Topic, drafts: &mut [Draft; 3]) -> Self {
        Self {
            topic,
            draft: std::mem::take(&mut drafts[topic as usize]),
            closing: false,
            focus: true,
            copied: false,
            invalid: false,
            #[cfg(windows)]
            pick: false,
            #[cfg(windows)]
            loading: None,
            #[cfg(windows)]
            failed: false,
            #[cfg(windows)]
            image_copied: false,
        }
    }
    pub fn keep(self, drafts: &mut [Draft; 3]) {
        drafts[self.topic as usize] = self.draft;
    }
    fn ready(&self) -> bool {
        !self.draft.title.trim().is_empty() && !self.draft.body.trim().is_empty()
    }
    fn issue(&self) -> (String, String) {
        let prefix = match self.topic {
            Topic::Bug => "Bug",
            Topic::Idea => "Feature",
            Topic::Review => "Feedback",
        };
        let title = format!(
            "[{prefix}] {}",
            self.draft.title.trim().replace(['\r', '\n'], " ")
        );
        let mut body = self.draft.body.trim().to_owned();
        if self.topic == Topic::Bug {
            body.push_str(&format!("\n\n---\n{}", system_info()));
        }
        (title, body)
    }
    fn link(&self) -> (url::Url, bool) {
        let (title, body) = self.issue();
        let mut link = url::Url::parse(&format!("{REPO}/issues/new")).unwrap();
        link.query_pairs_mut().append_pair("title", &title);
        let mut full = link.clone();
        full.query_pairs_mut().append_pair("body", &body);
        // Keep long Unicode reports intact without exceeding browser URL limits.
        if full.as_str().len() > 1900 {
            (link, true)
        } else {
            (full, false)
        }
    }
    #[cfg(windows)]
    pub fn pick_screenshot(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if !std::mem::take(&mut self.pick) {
            return;
        }
        match files::screenshot_dialog(frame) {
            Ok(Some(path)) => {
                let (tx, rx) = mpsc::channel();
                self.loading = Some(rx);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(read_png(&path));
                    ctx.request_repaint();
                });
            }
            Ok(None) => {}
            Err(_) => self.failed = true,
        }
        ctx.request_repaint();
    }
    #[cfg(windows)]
    fn screenshot_row(&mut self, ui: &mut Ui, c: &Canvas, x: f32, y: f32, w: f32) {
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(Some(pixels)) => {
                    let preview =
                        ui.ctx()
                            .load_texture("Screenshot", pixels.clone(), TextureOptions::LINEAR);
                    self.draft.shot = Some(Box::new(Screenshot { pixels, preview }));
                    self.loading = None;
                }
                Err(TryRecvError::Empty) => {
                    text(&c.p, x, y, "Loading…", 13., tone().mute);
                    return;
                }
                _ => {
                    self.failed = true;
                    self.loading = None;
                }
            }
        }
        if let Some(shot) = &self.draft.shot {
            let scale = (60. / shot.pixels.size[0] as f32).min(34. / shot.pixels.size[1] as f32);
            let size = shot.preview.size_vec2() * scale;
            c.p.image(
                shot.preview.id(),
                Rect::from_center_size(pos2(x + 30., y), size),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            if c.button(
                ui,
                r(x + 70., y - 17., 184., 34.),
                None,
                if self.image_copied {
                    "Copied"
                } else {
                    "Copy screenshot"
                },
                Kind::Normal,
            ) {
                ui.ctx().copy_image(shot.pixels.clone());
                self.image_copied = true;
                self.copied = false;
            }
            text(&c.p, x + 267., y, "Ctrl+V in GitHub", 13., tone().mute);
            let remove = hit(ui, r(x + w - 32., y - 16., 32., 32.));
            if interface::options().tooltips {
                remove.clone().on_hover_text(tr("Remove screenshot"));
            }
            if remove.hovered() || remove.has_focus() {
                c.p.rect_filled(remove.rect, 7, tone().hot.gamma_multiply(0.1));
            }
            c.icon(
                8,
                remove.rect.center(),
                14.,
                if remove.hovered() {
                    tone().hot
                } else {
                    tone().mute
                },
            );
            if remove.clicked() {
                self.draft.shot = None;
                self.image_copied = false;
            }
        } else {
            if c.button(
                ui,
                r(x, y - 17., 195., 34.),
                None,
                "Choose screenshot",
                Kind::Normal,
            ) {
                self.pick = true;
                self.failed = false;
            }
            text(
                &c.p,
                x + 210.,
                y,
                if self.failed {
                    "Cannot read PNG. Try a smaller file."
                } else {
                    "PNG · 20 MB · 16 MP"
                },
                13.,
                if self.failed { tone().hot } else { tone().mute },
            );
        }
    }

    fn field(&mut self, ui: &mut Ui, b: Rect, multi: bool) {
        let id = Id::new(("feedback-edit", self.topic, multi));
        let t = tone();
        let p = ui.painter().clone();
        let bg = p.add(Shape::Noop);
        let inner = b.shrink2(vec2(12., ((b.height() - 22.) * 0.5).clamp(2., 9.)));
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        let hint = if multi {
            self.topic.hint()
        } else {
            "Short summary"
        };
        let edit = if multi {
            TextEdit::multiline(&mut self.draft.body).desired_rows(3)
        } else {
            TextEdit::singleline(&mut self.draft.title).char_limit(100)
        };
        let edit = edit
            .id(id)
            .frame(false)
            .font(font(14.))
            .margin(0.)
            .desired_width(f32::INFINITY)
            .min_size(inner.size())
            .text_color(t.ink)
            .hint_text(RichText::new(tr(hint)).font(font(14.)).color(t.soft));
        let res = if multi {
            ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .auto_shrink([false, false])
                .show(&mut child, |ui| ui.add(edit))
                .inner
        } else {
            child.add(edit)
        };
        if !multi && self.focus && ui.is_visible() {
            res.request_focus();
            self.focus = false;
        }
        if !multi
            && res.lost_focus()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
        {
            ui.memory_mut(|m| m.request_focus(Id::new(("feedback-edit", self.topic, true))));
        }
        if res.changed() {
            self.copied = false;
            self.invalid = false;
        }
        let active = ui.ctx().animate_bool_with_time(
            id.with("active"),
            res.has_focus() || res.hovered(),
            interface::duration(0.14),
        );
        let missing = if multi {
            self.draft.body.trim().is_empty()
        } else {
            self.draft.title.trim().is_empty()
        };
        let edge = if self.invalid && missing {
            t.hot
        } else {
            t.edge.lerp_to_gamma(t.tab, active)
        };
        p.set(
            bg,
            epaint::RectShape::new(b, 7, t.paper, (1. + active * 0.4, edge), StrokeKind::Inside),
        );
    }

    pub fn show(&mut self, ctx: &Context, art: &Art) -> bool {
        let id = Id::new(("feedback", self.topic));
        let Some((_, alpha)) = motion::popup(ctx, id, (!self.closing).then_some(()), 0.21, 0.16)
        else {
            ctx.request_repaint();
            return true;
        };
        let size =
            (ctx.screen_rect().size() - window::offset(ctx) - vec2(30., 24.)).min(vec2(606., 532.));
        let area = Modal::default_area(id)
            .fade_in(false)
            .default_size(size)
            .anchor(
                Align2::CENTER_CENTER,
                window::offset(ctx) * 0.5 + vec2(0., interface::travel(6.) * (1. - alpha)),
            );
        let result = Modal::new(id)
            .area(area)
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((128. * alpha) as u8))
            .show(ctx, |ui| {
                ui.multiply_opacity(alpha);
                let (b, _) = ui.allocate_exact_size(size, Sense::hover());
                let c = Canvas {
                    p: ui.painter().clone(),
                    art,
                    uv: None,
                    street_blur: None,
                };
                c.dropdown_glass(b);
                let p = &c.p;
                let t = tone();
                let x = b.left() + 24.;
                let w = b.width() - 48.;
                let y = b.top();
                let compact = b.height() < 420.;
                let bottom = b.bottom() + if compact { 12. } else { 0. };
                let at = pos2(x + 15., y + 33.);
                p.circle_filled(at, 16., t.tab.gamma_multiply(0.12));
                self.topic.icon(p, at, t.tab);
                text(p, x + 44., y + 33., self.topic.label(), 20., t.ink);
                let close = hit(ui, r(x + w - 30., y + 17., 32., 32.));
                if interface::options().tooltips {
                    close.clone().on_hover_text(tr("Close and keep draft"));
                }
                let hover = ctx.animate_bool_with_time(
                    close.id.with("hover"),
                    close.hovered() || close.has_focus(),
                    interface::duration(0.14),
                );
                p.rect_filled(close.rect, 7, t.tab.gamma_multiply(0.1 * hover));
                c.icon(
                    8,
                    close.rect.center(),
                    16.,
                    t.mute.lerp_to_gamma(t.tab, hover),
                );
                text(
                    p,
                    x,
                    y + 69.,
                    "GitHub issues are public. Leave out personal information.",
                    13.,
                    t.mute,
                );
                let y = y - if compact { 32. } else { 0. };
                if !compact {
                    text(p, x, y + 105., "Title", 14., t.ink);
                    end(
                        p,
                        x + w,
                        y + 105.,
                        format!("{}/100", self.draft.title.chars().count()),
                        12.,
                        t.mute,
                    );
                }
                self.field(ui, r(x, y + 119., w, 39.), false);
                text(
                    p,
                    x,
                    y + 181.,
                    if self.topic == Topic::Bug {
                        "Steps and result"
                    } else if self.topic == Topic::Review {
                        "Your feedback"
                    } else {
                        "Your idea"
                    },
                    14.,
                    t.ink,
                );
                if self.topic == Topic::Bug {
                    end(p, x + w, y + 181., system_info(), 12., t.mute);
                }
                let extra = if cfg!(windows) { 52. } else { 0. };
                self.field(ui, r(x, y + 196., w, bottom - y - 306. - extra), true);
                #[cfg(windows)]
                self.screenshot_row(ui, &c, x, bottom - 132., w);
                let (link, long) = self.link();
                let note = if self.invalid {
                    "Enter a title and description."
                } else if cfg!(windows) && self.copied && long {
                    "Paste the description on GitHub before copying a screenshot."
                } else if long {
                    "Long text will be copied. Paste it into the GitHub description."
                } else {
                    "Sign in to GitHub to review and post your draft."
                };
                text(
                    p,
                    x,
                    bottom - 87.,
                    note,
                    13.,
                    if self.invalid { t.hot } else { t.mute },
                );
                let row = bottom - 60.;
                let clear = c.button(ui, r(x, row, 86., 38.), None, "Clear", Kind::Plain);
                let copy = c.button(
                    ui,
                    r(x + w - 380., row, 135., 38.),
                    None,
                    if self.copied { "Copied" } else { "Copy text" },
                    Kind::Normal,
                );
                let open = c.button(
                    ui,
                    r(x + w - 234., row, 234., 38.),
                    Some(24),
                    if long {
                        "Copy and open GitHub"
                    } else {
                        "Continue on GitHub"
                    },
                    Kind::Gold,
                );
                if !self.closing {
                    if clear {
                        #[cfg(windows)]
                        {
                            self.loading = None;
                            self.failed = false;
                            self.image_copied = false;
                        }
                        self.draft = Draft::default();
                        self.copied = false;
                        self.invalid = false;
                        self.focus = true;
                    } else if copy || open {
                        self.invalid = !self.ready();
                        if self.invalid {
                            let body = !self.draft.title.trim().is_empty();
                            ui.memory_mut(|m| {
                                m.request_focus(Id::new(("feedback-edit", self.topic, body)))
                            });
                        } else {
                            let (title, body) = self.issue();
                            #[cfg(windows)]
                            if copy || long {
                                self.image_copied = false;
                            }
                            if copy {
                                ctx.copy_text(format!("{title}\n\n{body}"));
                                self.copied = true;
                            } else {
                                if long {
                                    ctx.copy_text(body);
                                    self.copied = true;
                                }
                                external(ctx, link.as_str());
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                close.clicked()
            });
        if result.inner || result.should_close() {
            self.closing = true;
            ctx.request_repaint();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_does_not_share_diagnostics_or_files() {
        let mut drafts = Default::default();
        let mut form = Form::new(Topic::Review, &mut drafts);
        form.draft.title = "Atlas".into();
        form.draft.body = "Дякую за карту!".into();
        #[cfg(windows)]
        {
            let pixels = read_png(std::path::Path::new("assets/uce.png")).unwrap();
            let preview =
                Context::default().load_texture("test", pixels.clone(), TextureOptions::LINEAR);
            form.draft.shot = Some(Box::new(Screenshot { pixels, preview }));
            assert!(read_png(std::path::Path::new("Cargo.toml")).is_none());
        }
        let (link, long) = form.link();
        assert!(!long);
        let fields: Vec<_> = link.query_pairs().collect();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].1, "[Feedback] Atlas");
        assert_eq!(fields[1].1, "Дякую за карту!");
        form.keep(&mut drafts);
        assert!(!Form::new(Topic::Bug, &mut drafts).ready());
        assert!(Form::new(Topic::Review, &mut drafts).ready());
    }

    #[test]
    fn drafts_and_links_keep_topics_and_unicode_separate() {
        let mut drafts = Default::default();
        let mut bug = Form::new(Topic::Bug, &mut drafts);
        bug.draft.title = "Київ & Львів #1?".into();
        bug.draft.body = "Карта + 25%\n&labels=extra".into();
        let (link, long) = bug.link();
        assert!(!long);
        assert_eq!(link.host_str(), Some("github.com"));
        assert_eq!(link.path(), "/Shartiq/Ukraine-Climate-Explorer/issues/new");
        let params: Vec<_> = link.query_pairs().collect();
        assert_eq!(params.len(), 2);
        assert_eq!(params[0].1, "[Bug] Київ & Львів #1?");
        assert_eq!(params[1].1, bug.issue().1);
        assert!(params[1].1.contains(env!("CARGO_PKG_VERSION")));
        bug.keep(&mut drafts);
        let mut idea = Form::new(Topic::Idea, &mut drafts);
        assert!(!idea.ready());
        idea.draft.title = "New filters".into();
        idea.draft.body = "Щомісячні дані ".repeat(100);
        let (link, long) = idea.link();
        assert!(long);
        assert_eq!(link.query_pairs().count(), 1);
        assert_eq!(idea.issue().1, idea.draft.body.trim());
        idea.keep(&mut drafts);
        assert_eq!(
            Form::new(Topic::Bug, &mut drafts).draft.title,
            "Київ & Львів #1?"
        );
    }

    #[test]
    fn localized_forms_keep_actions_visible_at_large_scale() {
        let ctx = Context::default();
        fonts(&ctx);
        let art = Art::new(&ctx);
        let mut time = 0.;
        for language in [1, 2] {
            for family in 0..font_choices().len() {
                locale::set(locale::Preferences {
                    language,
                    interface: interface::Options {
                        font: family,
                        density: 2,
                        ..Default::default()
                    },
                    ..Default::default()
                });
                apply_fonts(&ctx);
                for topic in [Topic::Bug, Topic::Idea, Topic::Review] {
                    let mut form = Form::new(topic, &mut Default::default());
                    form.draft.body = "Довгий текст ".repeat(100);
                    #[cfg(windows)]
                    {
                        form.failed = true;
                    }
                    for size in [vec2(594., 414.), vec2(960., 640.)] {
                        let screen = Rect::from_min_size(Pos2::ZERO, size);
                        for step in 0..4 {
                            time += 0.3;
                            let out = ctx.run(
                                RawInput {
                                    time: Some(time),
                                    screen_rect: Some(screen),
                                    ..Default::default()
                                },
                                |ctx| {
                                    form.show(ctx, &art);
                                },
                            );
                            if step != 3 {
                                continue;
                            }
                            let mut actions = 0;
                            for shape in out.shapes {
                                let Shape::Text(t) = shape.shape else {
                                    continue;
                                };
                                let label = t.galley.text();
                                if ["Copy and open GitHub", "Clear", "Copy text"]
                                    .iter()
                                    .any(|key| tr(key) == label)
                                {
                                    let b = Rect::from_min_size(t.pos, t.galley.size());
                                    assert!(
                                        !t.galley.elided
                                            && screen.contains_rect(b)
                                            && shape.clip_rect.expand(1.).contains_rect(b),
                                        "{label} {b:?} {family}"
                                    );
                                    actions += 1;
                                }
                                if label == tr("Cannot read PNG. Try a smaller file.") {
                                    assert!(
                                        t.pos.x + t.galley.size().x <= size.x - 24.,
                                        "{label} {family}"
                                    );
                                }
                            }
                            assert_eq!(actions, 3);
                        }
                    }
                }
            }
        }
        locale::boot();
    }

    #[test]
    fn type_a_report_with_keyboard_at_large_scale() {
        let ctx = Context::default();
        fonts(&ctx);
        let art = Art::new(&ctx);
        let mut form = Form::new(Topic::Bug, &mut Default::default());
        for (index, events) in [
            vec![],
            vec![],
            vec![],
            vec![Event::Text("Мапа".into())],
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            vec![Event::Text("Місто не видно".into())],
        ]
        .into_iter()
        .enumerate()
        {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 594., 414.)),
                    time: Some(index as f64 * 0.3),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert!(!form.show(ctx, &art));
                },
            );
            assert!(
                !out.platform_output
                    .commands
                    .iter()
                    .any(|cmd| matches!(cmd, OutputCommand::OpenUrl(_)))
            );
        }
        assert_eq!(form.draft.title, "Мапа");
        assert_eq!(form.draft.body, "Місто не видно");
    }

    #[test]
    fn feedback_requires_text_and_explicit_action() {
        let ctx = Context::default();
        fonts(&ctx);
        locale::boot();
        let art = Art::new(&ctx);
        let mut form = Form::new(Topic::Bug, &mut Default::default());
        let mut time = 0.;
        let mut frame = |form: &mut Form, events| {
            time += 0.3;
            ctx.run(
                RawInput {
                    time: Some(time),
                    screen_rect: Some(r(0., 0., 1440., 942.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert!(!form.show(ctx, &art));
                },
            )
        };
        let _ = frame(&mut form, vec![]);
        let _ = frame(&mut form, vec![]);
        let out = frame(&mut form, vec![]);
        let button = |label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let open = button("Continue on GitHub");
        let copy = button("Copy text");
        let clear = button("Clear");
        let mut click = |form: &mut Form, pos| {
            let _ = frame(form, vec![Event::PointerMoved(pos)]);
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let _ = frame(form, vec![press(true)]);
            frame(form, vec![press(false)]).platform_output.commands
        };
        let empty = click(&mut form, open);
        assert!(form.invalid);
        assert!(!empty.iter().any(|c| matches!(c, OutputCommand::OpenUrl(_))));
        form.draft.title = "Map".into();
        form.draft.body = "No labels".into();
        let commands = click(&mut form, copy);
        assert!(commands.iter().any(
            |c| matches!(c,OutputCommand::CopyText(s) if s.starts_with("[Bug] Map\n\nNo labels"))
        ));
        assert!(
            !commands
                .iter()
                .any(|c| matches!(c, OutputCommand::OpenUrl(_)))
        );
        let commands = click(&mut form, open);
        assert!(
            commands
                .iter()
                .any(|c| matches!(c,OutputCommand::OpenUrl(u) if u.url==form.link().0.as_str()))
        );
        form.draft.body = "Дані ".repeat(500);
        let commands = click(&mut form, open);
        assert!(
            commands
                .iter()
                .any(|c| matches!(c,OutputCommand::CopyText(s) if s==&form.issue().1))
        );
        assert!(
            commands
                .iter()
                .any(|c| matches!(c,OutputCommand::OpenUrl(u) if !u.url.contains("body=")))
        );
        click(&mut form, clear);
        assert!(!form.ready());
    }
}
