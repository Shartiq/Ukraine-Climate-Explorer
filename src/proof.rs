use super::*;
mod latency;
pub use latency::{inject_click, latency_mode, sample_switch};

// Keep the physical framebuffer fixed. Feed egui the same logical bounds
// and density it receives on a Windows monitor at each display scale.
fn first_frame() -> usize {
    if std::env::args().any(|a| a == "--dpi-extra") {
        5
    } else {
        0
    }
}
pub fn dpi_mode() -> bool {
    std::env::args().any(|a| a == "--dpi-proof")
}
const SCALES: [u32; 8] = [100, 125, 150, 175, 200, 150, 200, 200];
pub fn scale_input(ctx: &Context, input: &mut RawInput) {
    let index = ctx
        .data(|d| d.get_temp::<(usize, f64, bool)>(Id::new("atlas-render")))
        .unwrap_or_else(|| (first_frame(), -1., false))
        .0;
    let scale = SCALES[index.min(SCALES.len() - 1)] as f32 / 100.;
    let ppp = scale * ctx.zoom_factor();
    if let Some(v) = input.viewports.get_mut(&ViewportId::ROOT) {
        v.native_pixels_per_point = Some(scale);
    }
    input.screen_rect = Some(r(0., 0., 1920. / ppp, 1080. / ppp));
    input.system_theme = Some(Theme::Dark);
}
impl Explorer {
    pub fn proof(&mut self, ctx: &Context) {
        if latency_mode() {
            if self.state.page != Page::Settings {
                activate(3, ctx);
                self.art.recolor();
                self.art.map(ctx);
                self.state.page = Page::Settings;
            }
            ctx.request_repaint();
            return;
        }
        if std::env::args().any(|arg| arg == "--switch-proof") {
            self.switch_proof(ctx);
            return;
        }
        let feedback_proof = std::env::args().any(|a| a == "--feedback-proof");
        let palette_proof = std::env::args().any(|a| a == "--palette-proof");
        let brand_proof = std::env::args().any(|a| a == "--brand-proof");
        let about_proof = brand_proof || std::env::args().any(|a| a == "--about-proof");
        let storage_proof = std::env::args().any(|a| a == "--storage-proof");
        let interface_proof = std::env::args().any(|a| a == "--interface-proof");
        let map_proof = std::env::args().any(|a| a == "--map-proof");
        let units_proof = std::env::args().any(|arg| arg == "--units-proof");
        let ukrainian = std::env::args().any(|arg| arg == "--uk-proof");
        let settings = !dpi_mode() && std::env::args().any(|arg| arg == "--settings-proof");
        let id = Id::new("atlas-render");
        let (mut index, mut start, mut requested) = ctx
            .data(|d| d.get_temp::<(usize, f64, bool)>(id))
            .unwrap_or_else(|| (first_frame(), -1., false));
        let now = ctx.input(|i| i.time);
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot {
                    image, user_data, ..
                } = e
                    && user_data.data.is_none()
                {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            if dpi_mode() && image.size != [1920, 1080] {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            let bytes = image
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>();
            image::save_buffer(
                if feedback_proof {
                    format!("feedback-{index}.png")
                } else if palette_proof {
                    format!("palette-{index}.png")
                } else if brand_proof {
                    format!("brand-{index}.png")
                } else if about_proof {
                    format!("about-{index}.png")
                } else if storage_proof {
                    format!("storage-{index}.png")
                } else if interface_proof {
                    format!("interface-{index}.png")
                } else if map_proof {
                    format!("map-settings-{index}.png")
                } else if units_proof {
                    format!("units-{index}.png")
                } else if settings {
                    format!(
                        "settings-{}-{index}.png",
                        if ukrainian { "uk" } else { "en" }
                    )
                } else if ukrainian {
                    format!(
                        "uk-{}-{index}.png",
                        if dpi_mode() { "dpi" } else { "proof" }
                    )
                } else if dpi_mode() {
                    format!("dpi-{}-{index}.png", SCALES[index])
                } else {
                    format!("proof-{index}.png")
                },
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            index += 1;
            start = -1.;
            requested = false;
        }
        let frames = if feedback_proof {
            3
        } else if palette_proof {
            6
        } else if about_proof {
            4
        } else if storage_proof {
            4
        } else if interface_proof {
            8
        } else if map_proof {
            7
        } else if units_proof {
            9
        } else if settings {
            THEMES.len() * 2
        } else if dpi_mode() {
            SCALES.len()
        } else {
            12
        };
        if index >= frames {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if ukrainian && start < 0. {
            locale::set(locale::Preferences {
                language: 2,
                ..Default::default()
            });
            self.state.atlas.tab =
                if (dpi_mode() && index == 4) || (!dpi_mode() && matches!(index, 9 | 10)) {
                    atlas::SettingsTab::Language
                } else {
                    atlas::SettingsTab::Appearance
                };
        }
        if feedback_proof {
            if start < 0. {
                start = now;
                activate([BOREALIS, SUNRISE, 2][index], ctx);
                self.art.recolor();
                self.state.page = Page::Settings;
                self.state.atlas.tab = atlas::SettingsTab::About;
                locale::set(locale::Preferences {
                    language: if index == 2 { 1 } else { 2 },
                    ..Default::default()
                });
                if index > 0 {
                    use about::feedback::{Form, Topic};
                    self.state.message = Some(Notice::Feedback(Form::new(
                        if index == 1 { Topic::Bug } else { Topic::Idea },
                        &mut self.state.drafts,
                    )));
                }
            }
        } else if palette_proof {
            if start < 0. {
                start = now;
                activate(if index < 3 { BLOSSOM } else { NOIR }, ctx);
                self.state.atlas.theme_scroll = if index < 3 { 0. } else { 2000. };
                self.art.recolor();
                self.state.page = if index % 3 == 1 {
                    Page::Explore
                } else {
                    Page::Settings
                };
                self.state.atlas.tab = if index % 3 == 2 {
                    atlas::SettingsTab::About
                } else {
                    atlas::SettingsTab::Appearance
                };
            }
        } else if about_proof {
            if start < 0. {
                start = now;
                activate([2, 0, 3, 1][index], ctx);
                if index > 0 {
                    self.state.updates.sample(true);
                }
                self.art.recolor();
                self.state.page = Page::Settings;
                self.state.atlas.tab = if !brand_proof && index == 2 {
                    atlas::SettingsTab::Interface
                } else {
                    atlas::SettingsTab::About
                };
                let mut p = locale::prefs();
                p.language = if index == 0 { 1 } else { 2 };
                p.interface.scale = if !brand_proof && index == 2 { 4 } else { 1 };
                locale::set(p);
                if !brand_proof && index == 3 {
                    self.state.message = Some(Notice::Licenses(Default::default()));
                }
            }
        } else if storage_proof {
            if start < 0. {
                start = now;
                activate([2, 0, 3, 1][index], ctx);
                if index > 0 {
                    self.state.updates.sample(true);
                }
                self.art.recolor();
                self.state.page = Page::Settings;
                self.state.atlas.tab = if index == 2 {
                    atlas::SettingsTab::Interface
                } else {
                    atlas::SettingsTab::Storage
                };
                let mut p = locale::prefs();
                p.language = if index == 0 { 1 } else { 2 };
                p.interface.scale = if index == 2 { 4 } else { 1 };
                locale::set(p);
                self.state.storage.sample(index == 3);
            }
        } else if interface_proof {
            if start < 0. {
                start = now;
                activate([2, 0, 1, 3, 2, 0, 2, 1][index], ctx);
                self.art.recolor();
                self.state.atlas.tab = atlas::SettingsTab::Interface;
                self.state.page = if index == 5 {
                    Page::Explore
                } else if index == 6 {
                    Page::Analyze
                } else {
                    Page::Settings
                };
                let mut p = locale::prefs();
                p.language = 1 + index % 2;
                p.interface = interface::Options {
                    scale: [1, 4, 2, 3, 0, 4, 3, 1][index],
                    font: [0, 2, 1, 3, 2, 1, 2, 3][index],
                    speed: 100,
                    reduced: index == 3,
                    tooltips: index != 3,
                    density: [1, 2, 0, 2, 1, 1, 2, 2][index],
                };
                locale::set(p);
            }
            if matches!(index, 5 | 6) && now - start < 0.5 {
                ctx.data_mut(|d| {
                    d.insert_temp(
                        Id::new("workspace-scroll").with("wheel"),
                        vec2(-500., -320.),
                    )
                });
            }
        } else if map_proof {
            if start < 0. {
                start = now;
                activate([0, 1, 2, 3, 2, 1, 2][index], ctx);
                if index >= 4
                    && let Some(camera) = &mut self.state.atlas.preview
                {
                    camera.preview_kyiv(if index == 4 { 2.8 } else { 8. });
                }
                self.art.recolor();
                self.state.page = Page::Settings;
                self.state.atlas.tab = atlas::SettingsTab::Map;
                let mut prefs = locale::prefs();
                prefs.language = 1 + index % 2;
                prefs.map.borders = index != 1 && index != 5;
                prefs.map.labels = index != 3;
                locale::set(prefs);
            }
        } else if units_proof {
            if start < 0. {
                start = now;
                activate([2, 0, 3, 1, 2, 1, 0, 3, 2][index], ctx);
                self.art.recolor();
                self.state.atlas.tab = atlas::SettingsTab::Units;
                self.state.page = [
                    Page::Settings,
                    Page::Explore,
                    Page::Analyze,
                    Page::Trends,
                    Page::Settings,
                    Page::Analyze,
                    Page::Trends,
                    Page::Explore,
                    Page::Trends,
                ][index];
                self.state.metric = if index == 2 { 1 } else { 0 };
                self.state.trends.metric = match index {
                    6 => 1,
                    8 => 3,
                    _ => 0,
                };
                locale::set(locale::Preferences {
                    language: if index < 4 { 1 } else { 2 },
                    units: if index < 4 {
                        units::Units::IMPERIAL
                    } else {
                        units::Units {
                            temperature: 2,
                            wind: 1,
                            solar: 1,
                            rain: 1,
                        }
                    },
                    ..Default::default()
                });
            }
        } else if settings {
            if start < 0. {
                start = now;
                activate(index % THEMES.len(), ctx);
                self.art.recolor();
                self.state.page = Page::Settings;
                self.state.atlas.tab = if index < THEMES.len() {
                    atlas::SettingsTab::Language
                } else {
                    atlas::SettingsTab::Appearance
                };
            }
        } else if dpi_mode() {
            if start < 0. {
                start = now;
                activate([2, 0, 1, 3, 2, 0, 2, 3][index], ctx);
                self.art.recolor();
                self.state.page = [
                    Page::Analyze,
                    Page::Explore,
                    Page::Trends,
                    Page::Saved,
                    Page::Settings,
                    Page::Analyze,
                    Page::Explore,
                    Page::Analyze,
                ][index];
                self.state.menu = (index == 5).then_some(Menu::City);
                self.state.atlas.follow_system = index == 4;
                self.state.metric = if index == 7 { 3 } else { 1 };
            }
        } else if start < 0. && index >= 6 {
            start = now;
            match index {
                6 => self.state.atlas.next = Some(0),
                7 => {}
                8 if ukrainian => {
                    self.state.page = Page::Analyze;
                    self.state.menu = Some(Menu::Period);
                }
                9 => {
                    self.state.menu = None;
                    self.state.page = Page::Settings;
                }
                10 => self.state.atlas.next = Some(1),
                11 => {}
                _ => {
                    self.state.atlas.next = Some(2);
                    let loc = Location::City(22);
                    self.state.query.primary = Some(loc);
                    self.state.camera.streets(loc, false);
                }
            }
        } else if start < 0. {
            start = now;
            let theme = [2, 0, 1, 3, 0, 2][index];
            activate(theme, ctx);
            self.art = Art::new(ctx);
            self.state.page = [
                Page::Analyze,
                Page::Explore,
                Page::Trends,
                Page::Saved,
                Page::Analyze,
                Page::Explore,
            ][index];
            if index == 5 {
                self.state.menu = None;
                self.state.reset();
            }
            if index == 4 {
                self.state.menu = Some(Menu::City);
            }
        }
        let delay = match index {
            6 | 10 => 0.33,
            7 | 11 => 0.8,
            8 => 2.5,
            _ => 1.9,
        };
        let delay = if units_proof {
            1.85
        } else if settings {
            1.1
        } else if dpi_mode() {
            1.95
        } else {
            delay
        };
        if now - start > delay && !requested {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            requested = true;
        }
        ctx.data_mut(|d| d.insert_temp(id, (index, start, requested)));
        ctx.request_repaint_after(std::time::Duration::from_millis(20));
    }
}

impl Explorer {
    // Alternate manual palettes with the Windows dark theme. Exclude startup,
    // record frame gaps in memory, and only write after the last transition.
    fn switch_proof(&mut self, ctx: &Context) {
        let id = Id::new("switch-proof");
        let now = ctx.input(|i| i.time);
        let (mut start, mut n, mut gaps) = ctx
            .data(|d| d.get_temp::<(f64, usize, Vec<f32>)>(id))
            .unwrap_or_else(|| {
                activate(2, ctx);
                self.art.recolor();
                // Model the usual path from Explore to Settings.
                self.art.map(ctx);
                self.state.page = Page::Settings;
                (now, 0, vec![])
            });
        let elapsed = now - start;
        if elapsed < 0.55 && n > 0 && !gaps.is_empty() {
            let gap = ctx.input(|i| i.unstable_dt) * 1000.;
            gaps[n - 1] = gaps[n - 1].max(gap);
            if n == 1 {
                ctx.data_mut(|d| {
                    d.get_temp_mut_or_default::<Vec<f32>>(id.with("first"))
                        .push(gap)
                });
            }
        }
        if elapsed > 0.85 {
            if n == 12 {
                let first = ctx
                    .data(|d| d.get_temp::<Vec<f32>>(id.with("first")))
                    .unwrap();
                std::fs::write(
                    "switch-proof.log",
                    format!("{gaps:?} first {:?}", &first[..first.len().min(14)]),
                )
                .unwrap();
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if n % 2 == 0 {
                self.state.atlas.next = Some([0, 1, 3][(n / 2) % 3]);
            } else {
                self.state.atlas.toggle_system();
            }
            start = now;
            n += 1;
            gaps.push(0.);
        }
        ctx.data_mut(|d| d.insert_temp(id, (start, n, gaps)));
        ctx.request_repaint();
    }
}
