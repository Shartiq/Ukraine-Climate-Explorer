//! About page and local license viewer.
use super::*;
use std::sync::LazyLock;

const REPO: &str = env!("CARGO_PKG_REPOSITORY");
const SOURCES: [(&str, &str, &str, usize); 6] = [
    (
        "NASA POWER",
        "Daily climate data",
        "https://power.larc.nasa.gov/",
        17,
    ),
    (
        "OpenStreetMap",
        "Street maps",
        "https://www.openstreetmap.org/copyright",
        0,
    ),
    (
        "geoBoundaries",
        "Administrative boundaries",
        "https://www.geoboundaries.org/",
        18,
    ),
    (
        "Natural Earth",
        "Land, rivers and roads",
        "https://www.naturalearthdata.com/",
        15,
    ),
    (
        "GeoNames",
        "City names and coordinates",
        "https://www.geonames.org/",
        10,
    ),
    (
        "Photon",
        "Address search",
        "https://github.com/komoot/photon",
        5,
    ),
];

fn platform() -> String {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "x86" => "x86",
        "aarch64" => "ARM64",
        other => other,
    };
    format!("{os} {arch}")
}
fn external(ctx: &Context, url: &str) {
    ctx.open_url(OpenUrl::new_tab(url));
}
#[path = "feedback.rs"]
pub(super) mod feedback;

impl State {
    pub fn about_page(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, footer: f32) {
        let p = &c.p;
        let t = tone();
        let mut fx = Motion::new(self, p);
        let width = (right - x - 74.) * 0.54;
        let edge = x + width;
        let start = edge + 74.;
        let w = right - start;
        let d = interface::density();
        fx.panel(0., vec2(0., 5.));
        brand::badge(p, r(x, 189., 80., 80.));
        text(p, x + 102., 211., "Ukraine Climate Explorer", 25., t.ink);
        text(
            p,
            x + 102.,
            248.,
            locale::msg(
                "Version {0}  ·  {1}",
                &[env!("CARGO_PKG_VERSION"), &platform()],
            ),
            14.,
            t.mute,
        );
        text(
            p,
            x,
            303.,
            "Explore, compare and understand Ukraine’s climate.",
            15.,
            t.mute,
        );
        line(p, x, 339., width);
        fx.panel(45., vec2(0., 5.));
        self.updates.panel(ui, c, x, edge);
        line(p, x, 553., width);
        fx.panel(85., vec2(0., 4.));
        text(p, x, 591., "Community & feedback", 17., t.ink);
        let repo = r(x, 617., width, 40.);
        let response = hit(ui, repo);
        let (shape, ink) = control(p, repo, &response, Kind::Normal, false);
        p.add(shape);
        text(p, x + 17., repo.center().y, "GitHub repository", 13., ink);
        c.icon(24, repo.right_center() - vec2(21., 0.), 17., ink);
        if response.clicked() {
            external(ui.ctx(), REPO);
        }
        let half = (width - 12.) * 0.5;
        for (i, kind) in [feedback::Topic::Bug, feedback::Topic::Idea]
            .into_iter()
            .enumerate()
        {
            let rect = r(
                x + i as f32 * (half + 12.),
                673. + d * 3.,
                half,
                40. + d * 4.,
            );
            let response = hit(ui, rect);
            let (shape, ink) = control(p, rect, &response, Kind::Normal, false);
            p.add(shape);
            kind.icon(p, rect.left_center() + vec2(22., 0.), t.tab);
            text(
                p,
                rect.left() + 41.,
                rect.center().y,
                kind.label(),
                13.,
                ink,
            );
            if response.clicked() {
                self.message = Some(Notice::Feedback(feedback::Form::new(
                    kind,
                    &mut self.drafts,
                )));
            }
        }
        text(
            p,
            x,
            742. + d * 4.,
            "Review your draft before posting it on GitHub.",
            13.,
            t.mute,
        );
        fx.panel(45., vec2(5., 0.));
        p.vline(edge + 37., 191. ..=footer - 75., (1., t.grid));
        text(p, start, 205., "Data sources", 17., t.ink);
        for (i, (name, desc, url, icon)) in SOURCES.iter().enumerate() {
            fx.item(i as f32 * 35.);
            let y = 267. + i as f32 * (68. + d * 3.);
            let b = r(start - 10., y - 29., w + 20., 58. + d * 3.);
            let response = hit(ui, b);
            let hover = ui.ctx().animate_bool_with_time(
                response.id.with("source"),
                response.hovered(),
                interface::duration(0.15),
            );
            p.rect_filled(b, 7, t.tab.gamma_multiply(hover * 0.08));
            let ink = if i == 0 {
                t.tab
            } else {
                t.mute.lerp_to_gamma(t.tab, hover)
            };
            c.icon(*icon, pos2(start + 12., y), 21., ink);
            text(
                p,
                start + 45.,
                y - 11.,
                name,
                15.,
                if i == 0 { t.tab } else { t.ink },
            );
            text(p, start + 45., y + 12., desc, 13., t.mute);
            c.icon(
                24,
                pos2(right - 12., y),
                17.,
                t.mute.lerp_to_gamma(t.tab, hover),
            );
            if response.clicked() {
                external(ui.ctx(), url);
            }
        }
        fx.finish_item();
        line(p, start, 661. + d * 10., w);
        if c.button(
            ui,
            r(start, 691. + d * 8., w, 40.),
            Some(22),
            "Open-source licenses",
            Kind::Normal,
        ) {
            self.message = Some(Notice::Licenses(Default::default()));
        }
        fx.panel(120., vec2(0., 4.));
        line(p, x, footer - 43., right - x);
        text(
            p,
            x,
            footer,
            format!(
                "© 2026 {}  ·  Ukraine Climate Explorer",
                env!("CARGO_PKG_AUTHORS")
            ),
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 165., footer - 19., 165., 38.),
            None,
            "MIT License",
            Kind::Plain,
        ) {
            self.message = Some(Notice::Licenses(Default::default()));
        }
    }
}

struct Entry {
    name: String,
    body: String,
    url: String,
}
static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut items = vec![];
    let mut add = |name: &str, body: &str, url: &str| {
        items.push(Entry {
            name: name.into(),
            body: body.into(),
            url: url.into(),
        })
    };
    let mit = include_str!("../LICENSE.txt")
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|para| para.lines().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n\n");
    add("UCE Atlas", &mit, REPO);
    add(
        "Manrope",
        include_str!("../assets/OFL.txt"),
        "https://github.com/googlefonts/manrope",
    );
    add(
        "Inter",
        include_str!("../assets/inter-OFL.txt"),
        "https://github.com/rsms/inter",
    );
    add(
        "JetBrains Mono",
        include_str!("../assets/mono-OFL.txt"),
        "https://github.com/JetBrains/JetBrainsMono",
    );
    add(
        "NASA POWER",
        "NASA POWER Project · NASA Langley Research Center. Daily meteorological and solar energy data. See the project documentation for citation and data-use guidance.",
        "https://power.larc.nasa.gov/docs/",
    );
    add(
        "OpenStreetMap",
        "© OpenStreetMap contributors. Open Database License (ODbL) 1.0. Street map tiles and address data.",
        "https://www.openstreetmap.org/copyright",
    );
    add(
        "geoBoundaries",
        "UKR ADM1 · UKR-ADM1-14850775 (2017). © OpenStreetMap contributors, Wambacher. ODbL 1.0. Boundaries clipped to Natural Earth land polygons and reprojected.",
        "https://opendatacommons.org/licenses/odbl/1-0/",
    );
    add(
        "Natural Earth",
        "Natural Earth 1:10m. Public domain. Land, roads, rivers, lakes and borders. The Kakhovka Reservoir polygon was removed from the lake fill.",
        "https://www.naturalearthdata.com/about/terms-of-use/",
    );
    add(
        "GeoNames",
        "GeoNames cities15000 · CC BY 4.0. Selected Ukrainian cities with adapted labels and transliterations.",
        "https://creativecommons.org/licenses/by/4.0/",
    );
    add(
        "Photon",
        "Photon by komoot. Address search using © OpenStreetMap contributors data (ODbL 1.0).",
        "https://github.com/komoot/photon",
    );
    type Catalog = (Vec<(String, String, String, Vec<usize>)>, Vec<String>);
    let (packages, texts): Catalog =
        serde_json::from_str(include_str!("../assets/dependencies.json"))
            .expect("embedded dependency catalog");
    for (name, mut body, url, ids) in packages {
        for id in ids {
            body.push_str("\n\n");
            body.push_str(&texts[id]);
        }
        add(&name, &body, &url);
    }
    items
});
#[derive(Default)]
pub struct Licenses {
    selected: usize,
    closing: bool,
}
impl Licenses {
    pub fn show(&mut self, ctx: &Context, art: &Art) -> bool {
        let id = Id::new("licenses");
        let Some((_, alpha)) = motion::popup(ctx, id, (!self.closing).then_some(()), 0.21, 0.16)
        else {
            return true;
        };
        let t = tone();
        let size =
            (ctx.screen_rect().size() - window::offset(ctx) - vec2(60., 60.)).min(vec2(940., 638.));
        let area = Modal::default_area(id)
            .fade_in(false)
            .default_size(size)
            .anchor(Align2::CENTER_CENTER, window::offset(ctx) * 0.5);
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
                let x = b.left() + 25.;
                let right = b.right() - 25.;
                let y = b.top() + 34.;
                text(p, x, y, "Open-source licenses", 20., t.ink);
                let close = hit(ui, r(right - 30., y - 15., 30., 30.));
                c.icon(
                    8,
                    close.rect.center(),
                    16.,
                    if close.hovered() { t.tab } else { t.mute },
                );
                line(p, x, y + 31., right - x);
                let top = y + 47.;
                let bottom = b.bottom() - 24.;
                let split = x + 279.;
                p.vline(split, top..=bottom, (1., t.grid));
                let mut list =
                    ui.new_child(UiBuilder::new().max_rect(r(x, top, 265., bottom - top)));
                ScrollArea::vertical()
                    .id_salt("license-list")
                    .show(&mut list, |ui| {
                        for (i, entry) in ENTRIES.iter().enumerate() {
                            let group = match i {
                                0 => Some("Project"),
                                1 => Some("Fonts"),
                                4 => Some("Data sources"),
                                10 => Some("Dependencies"),
                                _ => None,
                            };
                            if let Some(label) = group {
                                let (row, _) =
                                    ui.allocate_exact_size(vec2(245., 32.), Sense::hover());
                                text(
                                    ui.painter(),
                                    row.left() + 8.,
                                    row.center().y,
                                    label,
                                    13.,
                                    t.mute,
                                );
                            }
                            let (row, res) =
                                ui.allocate_exact_size(vec2(245., 32.), Sense::click());
                            let res = res.on_hover_cursor(CursorIcon::PointingHand);
                            if res.clicked() {
                                self.selected = i;
                            }
                            let pen = ui.painter().with_clip_rect(row);
                            if self.selected == i || res.hovered() {
                                pen.rect_filled(
                                    row,
                                    6,
                                    if i == self.selected {
                                        t.tab.gamma_multiply(0.14)
                                    } else {
                                        t.grid.gamma_multiply(0.4)
                                    },
                                );
                            }
                            text(
                                &pen,
                                row.left() + 8.,
                                row.center().y,
                                &entry.name,
                                13.,
                                if self.selected == i { t.tab } else { t.ink },
                            );
                        }
                    });
                let entry = &ENTRIES[self.selected];
                let left = split + 24.;
                text(p, left, top + 14., &entry.name, 16., t.ink);
                let mut detail = ui.new_child(UiBuilder::new().max_rect(r(
                    left,
                    top + 46.,
                    right - left,
                    bottom - top - 101.,
                )));
                ScrollArea::vertical()
                    .id_salt(("license-body", self.selected))
                    .show(&mut detail, |ui| {
                        ui.add(
                            Label::new(RichText::new(&entry.body).font(font(13.)).color(t.ink))
                                .wrap()
                                .selectable(true),
                        );
                        if !entry.body.contains('\n') {
                            ui.add_space(12.);
                            ui.label(
                                RichText::new(tr("See the source page for the full license text."))
                                    .font(font(13.))
                                    .color(t.mute),
                            );
                        }
                    });
                if c.button(
                    ui,
                    r(left, bottom - 37., 205., 37.),
                    Some(24),
                    "Open source page",
                    Kind::Normal,
                ) {
                    external(ctx, &entry.url);
                }
                close.clicked()
                    || c.button(
                        ui,
                        r(right - 125., bottom - 37., 125., 37.),
                        None,
                        "Done",
                        Kind::Gold,
                    )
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
    fn catalog_has_project_fonts_data_and_dependencies() {
        assert!(ENTRIES[0].body.contains("Copyright (c) 2026 Shartiq"));
        assert!(
            ENTRIES
                .iter()
                .all(|e| !e.body.is_empty() && e.url.starts_with("https://"))
        );
        for (name, ..) in SOURCES {
            assert!(ENTRIES.iter().any(|e| e.name == name));
        }
        assert!(ENTRIES.iter().any(|e| e.name.starts_with("eframe v")));
    }
    #[test]
    fn only_active_links_request_browser_and_licenses_open_locally() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        app.state.page = Page::Settings;
        app.state.atlas.tab = atlas::SettingsTab::About;
        let mut time = 0.;
        let mut click = |app: &mut Explorer, x, y| {
            let pos = pos2(x, y + window::HEIGHT);
            let mut links = vec![];
            for events in [
                vec![],
                vec![Event::PointerMoved(pos)],
                vec![Event::PointerButton {
                    pos,
                    pressed: true,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }],
                vec![Event::PointerButton {
                    pos,
                    pressed: false,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }],
                vec![],
                vec![],
            ] {
                time += 0.3;
                let output = ctx.run(
                    RawInput {
                        events,
                        time: Some(time),
                        screen_rect: Some(r(0., 0., 1440., 942.)),
                        ..Default::default()
                    },
                    |ctx| app.frame(ctx),
                );
                for cmd in output.platform_output.commands {
                    if let OutputCommand::OpenUrl(url) = cmd {
                        links.push(url.url);
                    }
                }
            }
            links
        };
        for (x, y) in [(380., 463.), (755., 516.)] {
            assert!(click(&mut app, x, y).is_empty());
            assert!(app.state.message.is_none());
        }
        for (x, topic) in [(240., feedback::Topic::Bug), (610., feedback::Topic::Idea)] {
            assert!(click(&mut app, x, 691.).is_empty());
            assert!(matches!(&app.state.message,Some(Notice::Feedback(f)) if f.topic==topic));
            assert!(click(&mut app, 100., 300.).is_empty());
            assert!(app.state.message.is_none());
        }
        app.state.updates.sample(false);
        assert_eq!(
            click(&mut app, 300., 463.),
            [format!("{REPO}/releases/tag/v9.10.0")]
        );
        app.state.updates.sample(true);
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            assert_eq!(
                click(&mut app, 300., 463.),
                [format!(
                    "{REPO}/releases/download/v9.10.0/UCE-Atlas-9.10.0-Windows-x64-Setup.exe"
                )]
            );
        }
        assert_eq!(click(&mut app, 400., 637.), [REPO]);
        for (i, (_, _, url, _)) in SOURCES.iter().enumerate() {
            assert_eq!(click(&mut app, 1050., 267. + i as f32 * 68.), [*url]);
        }
        assert!(click(&mut app, 1020., 710.).is_empty());
        assert!(matches!(app.state.message, Some(Notice::Licenses(_))));
        assert!(click(&mut app, 361., 334.).is_empty());
        assert!(matches!(&app.state.message,Some(Notice::Licenses(l)) if l.selected==1));
        click(&mut app, 1100., 725.);
        assert!(app.state.message.is_none());
    }
}
