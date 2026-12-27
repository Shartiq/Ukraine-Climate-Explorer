use super::*;
use std::{fmt::Write, fs, path::PathBuf};
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Item {
    page: Page,
    q: Query,
    location: bool,
    metric: usize,
    aggregation: usize,
    base: [i32; 2],
    years: [i32; 2],
    season: usize,
    date: String,
    preview: Vec<Vec<f32>>,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    addresses: [Option<String>; 2],
}
impl Item {
    fn name(&self) -> String {
        let a = self.addresses[0]
            .clone()
            .unwrap_or_else(|| self.q.primary.display());
        if self.location {
            return a;
        }
        if self.page == Page::Trends {
            return format!("{a} — {} trends", METRICS[self.metric]);
        }
        if let Some(b) = self.q.comparison {
            format!(
                "{a} vs {} — Climate Comparison",
                self.addresses[1].clone().unwrap_or_else(|| b.display())
            )
        } else {
            format!("{a} — Climate study")
        }
    }
    fn valid(&self) -> bool {
        self.q.primary.valid()
            && self.q.comparison.is_none_or(Location::valid)
            && self.q.start <= self.q.end
            && self.metric < 4
            && self.aggregation < 4
            && self.season < 5
            && [self.years, self.base]
                .iter()
                .all(|v| v[0] >= 1981 && v[0] <= v[1] && v[1] <= 9999)
    }
}
pub(super) fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Ukraine Climate Explorer")
}
#[derive(Default)]
pub struct Library {
    items: Vec<Item>,
    tab: usize,
    search: String,
    filter: usize,
    oldest: bool,
    list: bool,
    readonly: bool,
}
impl Library {
    pub fn load() -> Self {
        let path = dir().join("saved.json");
        if !path.exists() {
            return Self::default();
        }
        match fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Item>>(&b).ok())
        {
            Some(items) if items.iter().all(Item::valid) => Self {
                items,
                ..Default::default()
            },
            _ => Self {
                readonly: true,
                ..Default::default()
            },
        }
    }
    fn store(&self) -> Result<(), String> {
        if self.readonly {
            return Err("Cannot read saved.json. Existing file preserved.".into());
        }
        fs::create_dir_all(dir())
            .and_then(|_| fs::write(dir().join("saved.tmp"), serde_json::to_vec(&self.items)?))
            .and_then(|_| fs::rename(dir().join("saved.tmp"), dir().join("saved.json")))
            .map_err(|e| e.to_string())
    }
}
impl State {
    pub fn export(&mut self, choose: impl FnOnce(&str) -> Result<Option<PathBuf>, String>) {
        let trend = self.page == Page::Trends;
        let report = if trend {
            self.trends.current()
        } else {
            self.current()
        };
        let Some(report) = report else { return };
        let suggested = format!(
            "UCE-{}.csv",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        );
        let path = match choose(&suggested) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => {
                self.message = Some(Notice::Error(error));
                return;
            }
        };
        let mut csv = String::from(
            "City,Latitude,Longitude,Date,T2M_C,Precip_mm,Wind_m_s,Solar_kWh_m2,Humidity_pct\n",
        );
        let mut rows = 0;
        for (idx, city) in report.cities.iter().enumerate() {
            let place = if idx == 0 {
                report.query.primary
            } else {
                report.query.comparison.unwrap()
            };
            let (_, lat, lon) = place.info();
            let label = if place.custom() {
                let address = self
                    .addresses
                    .saved(place)
                    .unwrap_or_else(|| place.display());
                format!("\"{}\"", address.replace('"', "\"\""))
            } else {
                city.name.to_owned()
            };
            for (i, (day, _)) in city.daily.iter().enumerate() {
                if trend && !(self.trends.years[0]..=self.trends.years[1]).contains(&day.year()) {
                    continue;
                }
                let _ = write!(csv, "{label},{lat:.6},{lon:.6},{day}");
                for k in 0..5 {
                    csv.push(',');
                    if let Some(v) = city.series(k)[i].1 {
                        let _ = write!(csv, "{v}");
                    }
                }
                csv.push('\n');
                rows += 1;
            }
        }
        self.message = Some(match fs::write(&path, csv) {
            Ok(()) => Notice::Exported {
                path,
                rows,
                copied: false,
                folder_error: false,
            },
            Err(e) => Notice::Error(format!("Could not save the CSV file. {e}")),
        });
    }
    pub fn save(&mut self, location: bool) {
        let trend = self.page == Page::Trends;
        let t = &self.trends;
        let Some(q) = (if trend {
            t.query()
        } else {
            self.query.request()
        }) else {
            self.message = Some(Notice::Info("Select a location before saving."));
            return;
        };
        let metric = if trend {
            t.metric
        } else if self.page == Page::Analyze {
            self.metric
        } else {
            0
        };
        let data = if trend { t.current() } else { self.current() };
        if (data.is_none() && !location) || q.start > q.end {
            self.message = Some(Notice::Info("Load data before saving a study."));
            return;
        }
        let mut preview = Vec::new();
        if !location && let Some(report) = data {
            for city in &report.cities {
                let points = city.series(metric);
                let values = analytics::group(
                    points,
                    if trend { 3 } else { self.aggregation },
                    if trend { t.season } else { 0 },
                    if trend { t.years } else { [0, 9999] },
                    false,
                );
                let samples = values
                    .chunks(values.len().div_ceil(48).max(1))
                    .map(|part| (part.iter().map(|v| v.1).sum::<f64>() / part.len() as f64) as f32)
                    .collect();
                preview.push(samples);
            }
        }
        if location
            && self
                .library
                .items
                .iter()
                .any(|a| a.location && a.q.primary == q.primary)
        {
            self.message = Some(Notice::Info("Location already saved"));
            return;
        }
        self.library.items.insert(
            0,
            Item {
                page: self.page,
                q,
                location,
                metric,
                aggregation: self.aggregation,
                base: t.base,
                years: t.years,
                season: t.season,
                date: chrono::Local::now().format("%d.%m.%Y").to_string(),
                preview,
                mode: self.chart.mode,
                addresses: [
                    self.addresses.saved(q.primary),
                    q.comparison.and_then(|p| self.addresses.saved(p)),
                ],
            },
        );
        self.library.tab = usize::from(location);
        self.message = Some(match self.library.store() {
            Ok(()) => Notice::Info(if location {
                "Location saved"
            } else {
                "Study saved"
            }),
            Err(e) => {
                self.library.items.remove(0);
                Notice::Error(e)
            }
        });
    }
    fn open_item(&mut self, item: Item, ctx: &Context) {
        // Older libraries may have selections made before the Ukraine filter.
        // Keep their entries readable without allowing an invalid selection.
        if !item.q.primary.in_ukraine()
            || (!item.location && item.q.comparison.is_some_and(|v| !v.in_ukraine()))
        {
            self.message = Some(Notice::Info("This saved selection is outside Ukraine."));
            return;
        }
        for (place, label) in [Some(item.q.primary), item.q.comparison]
            .into_iter()
            .zip(item.addresses)
        {
            if let (Some(place), Some(label)) = (place, label) {
                self.addresses.remember(place, label);
            }
        }
        self.compact = false;
        self.page = item.page;
        self.location = true;
        self.camera.reset(false);
        if item.location {
            self.page = Page::Explore;
            self.select_city(item.q.primary);
            if item.q.primary.custom() {
                self.camera.streets(item.q.primary, false);
            }
            return;
        }
        if item.page == Page::Trends {
            let t = &mut self.trends;
            t.city = Some(item.q.primary);
            t.metric = item.metric;
            t.years = item.years;
            t.base = item.base;
            t.season = item.season;
            t.zoom = Default::default();
            if t.current().is_none() {
                let archive = data::archived_trend();
                if item.q.primary == archive.query.primary
                    && item.q.start >= archive.query.start
                    && item.q.end <= archive.query.end
                {
                    t.set_report(archive);
                } else {
                    self.load(ctx, true)
                }
            }
        } else {
            self.query_select(item.q.primary);
            self.query = item.q.into();
            if item.q.primary.custom() {
                self.camera.streets(item.q.primary, false);
            }
            self.analyze_zoom = Default::default();
            self.metric = item.metric;
            self.aggregation = item.aggregation;
            if self.current().is_none() {
                if item.q == data::example().query {
                    self.report = Some(data::example());
                } else {
                    self.load(ctx, false)
                }
            }
            self.chart.mode = item.mode;
            self.chart.reset(item.q.comparison.is_some());
        }
    }
    pub fn saved(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let (dx, dy) = extra(ui);
        let mut fx = Motion::new(self, p);
        fx.panel(0., vec2(0., -7.));
        c.glass(r(149., 32., 1259. + dx, 836. + dy));
        let l = &mut self.library;
        let n = l.items.iter().filter(|i| i.location).count();
        text(p, 170., 69., "Saved", 24., FG);
        mono(
            p,
            170.,
            96.,
            format!(
                "{} {}  ·  {n} {}",
                l.items.len() - n,
                if l.items.len() - n == 1 {
                    "study"
                } else {
                    "studies"
                },
                if n == 1 { "location" } else { "locations" }
            ),
            DIM,
        );
        fx.item(55.);
        let b = r(1067. + dx, 58., 320., 40.);
        p.rect(b, 12, white(15), (1., white(33)), StrokeKind::Inside);
        let search = ui.put(
            b,
            TextEdit::singleline(&mut l.search)
                .id_salt("saved-search")
                .frame(false)
                .margin(Margin {
                    left: 41,
                    right: 12,
                    top: 0,
                    bottom: 0,
                })
                .vertical_align(Align::Center)
                .desired_width(f32::INFINITY)
                .hint_text(RichText::new("Search studies and locations").color(MID))
                .font(font(13.)),
        );
        let focus =
            ui.ctx()
                .animate_bool_with_time(search.id.with("focus"), search.has_focus(), 0.18);
        let hover = ui
            .ctx()
            .animate_bool_with_time(search.id.with("over"), search.hovered(), 0.16);
        p.rect_stroke(
            b,
            12,
            (1., GOLD.gamma_multiply(0.54 * focus + 0.12 * hover)),
            StrokeKind::Inside,
        );
        c.icon(
            5,
            b.left_center() + vec2(21., 0.),
            18.,
            FG.lerp_to_gamma(GOLD, focus),
        );
        let tabs = ["Saved Studies", "Saved Locations"];
        if ui.input(|i| i.time) == self.entered {
            // Saving a study or location can change the selected tab while away.
            reset_segments(ui, &tabs, l.tab);
        }
        fx.panel(55., Vec2::ZERO);
        segments(ui, r(170., 119., 300., 40.), &tabs, &mut l.tab);
        // Later toolbar buttons must not move the switch's scale pivot.
        fx.finish();
        let locations = l.tab == 1;
        if !l.items.is_empty() {
            if !locations {
                for (i, title) in ["All", "Explore", "Compare", "Trends"].iter().enumerate() {
                    fx.item(60. + i as f32 * 40.);
                    if c.button(
                        ui,
                        r(486. + 103. * i as f32, 123., 98., 32.),
                        Some([17, 0, 1, 2][i]),
                        title,
                        if l.filter == i {
                            Kind::Active
                        } else {
                            Kind::Normal
                        },
                    ) {
                        l.filter = i;
                    }
                }
            }
            fx.item(145.);
            if c.button(
                ui,
                r(1111. + dx, 119., 176., 40.),
                Some(9),
                if l.oldest {
                    "Oldest first"
                } else {
                    "Newest first"
                },
                Kind::Normal,
            ) {
                l.oldest = !l.oldest;
            }
            for i in 0..2 {
                if c.button(
                    ui,
                    r(1303. + dx + 44. * i as f32, 119., 40., 40.),
                    Some([18, 4][i]),
                    "",
                    if l.list == (i == 1) {
                        Kind::Active
                    } else {
                        Kind::Normal
                    },
                ) {
                    l.list = i == 1;
                }
            }
        }
        let mut ids: Vec<_> = l
            .items
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.location == locations
                    && (locations
                        || l.filter == 0
                        || a.page
                            == [Page::Saved, Page::Explore, Page::Analyze, Page::Trends][l.filter])
                    && format!("{} {}", a.name(), a.q.primary.display())
                        .to_lowercase()
                        .contains(&l.search.to_lowercase())
            })
            .map(|(i, _)| i)
            .collect();
        if l.oldest {
            ids.reverse();
        }
        fx.refresh("library-view", (l.tab, l.filter, l.oldest, l.list));
        fx.result(125., vec2(0., 14.));
        if ids.is_empty() {
            p.image(
                c.art.empty.id(),
                r(648. + dx * 0.5, 343. + dy * 0.5, 260., 150.),
                r(0., 0., 1., 1.),
                Color32::WHITE,
            );
            center(
                p,
                pos2(778. + dx * 0.5, 532. + dy * 0.5),
                if l.readonly {
                    "Unable to read saved studies"
                } else if !l.search.is_empty() || (!locations && l.filter != 0) {
                    "No matches"
                } else if locations {
                    "No saved locations yet"
                } else {
                    "No saved studies yet"
                },
                20.,
                FG,
            );
            center(
                p,
                pos2(778. + dx * 0.5, 563. + dy * 0.5),
                if locations {
                    "Save a city from the map in Explore."
                } else {
                    "Explore climate data and save your first study."
                },
                13.,
                MID,
            );
            if c.button(
                ui,
                r(705. + dx * 0.5, 595. + dy * 0.5, 147., 40.),
                Some(0),
                "Go to Explore",
                Kind::Gold,
            ) {
                self.page = Page::Explore;
            }
            return;
        }
        let mut open = None;
        let mut remove = None;
        let mut grid =
            ui.new_child(UiBuilder::new().max_rect(r(170., 175., 1217. + dx, 688. + dy)));
        grid.set_clip_rect(grid.max_rect());
        ScrollArea::vertical()
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut grid, |ui| {
                let cols = if l.list {
                    1
                } else {
                    ((1233. + dx) / 411.).floor() as usize
                };
                let h = if l.list {
                    108.
                } else if locations {
                    322.
                } else {
                    274.
                };
                let w = (1233. + dx) / cols as f32 - 16.;
                let origin = ui.cursor().min;
                let p = ui.painter().clone();
                let cc = Canvas {
                    street_blur: None,
                    p: p.clone(),
                    art: c.art,
                    uv: None,
                };
                let count = ids.len() + usize::from(locations && !l.list);
                ui.set_min_height(count.div_ceil(cols) as f32 * (h + 16.));
                if count > ids.len() {
                    let x = origin.x + (ids.len() % cols) as f32 * (w + 16.);
                    let y = origin.y + (ids.len() / cols) as f32 * (h + 16.);
                    let b = r(x, y, w, h);
                    p.rect_stroke(b, 12, (1., white(32)), StrokeKind::Inside);
                    cc.icon(10, b.center() - vec2(0., 48.), 24., MID);
                    center(
                        &p,
                        b.center() - vec2(0., 14.),
                        "Save another point",
                        16.,
                        FG,
                    );
                    center(
                        &p,
                        b.center() + vec2(0., 14.),
                        "Pick a point on the map in Explore.",
                        12.,
                        MID,
                    );
                    if cc.button(
                        ui,
                        r(x + (w - 151.) / 2., y + 194., 151., 40.),
                        Some(6),
                        "Go to Explore",
                        Kind::Plain,
                    ) {
                        self.page = Page::Explore;
                    }
                }
                for (k, &id) in ids.iter().enumerate() {
                    let a = &l.items[id];
                    let x = origin.x + (k % cols) as f32 * (w + 16.);
                    let y = origin.y + (k / cols) as f32 * (h + 16.);
                    if !ui.is_rect_visible(r(x, y, w, h)) {
                        continue;
                    }
                    let beat = (k % cols + 2 * (k / cols)).min(6) as f32;
                    fx.result(90. + beat * 32., vec2(0., 16.));
                    card(&p, r(x, y, w, h));
                    let b = r(
                        x + 13.,
                        y + 13.,
                        if l.list { 200. } else { w - 26. },
                        if l.list {
                            82.
                        } else if locations {
                            196.
                        } else {
                            120.
                        },
                    );
                    fx.item(52.);
                    p.rect_filled(b, 9, BG);
                    if locations {
                        let mid = map::location_uv(a.q.primary);
                        let size = vec2(0.23, 0.23 * 1.6 * b.height() / b.width());
                        let min =
                            (mid - size / 2.).clamp(Pos2::ZERO, pos2(1. - size.x, 1. - size.y));
                        p.add(
                            epaint::RectShape::filled(b, 9, Color32::WHITE)
                                .with_texture(c.art.map.id(), Rect::from_min_size(min, size)),
                        );
                        explore::pin(&p, b.min + (mid - min) / size * b.size());
                    } else {
                        let (lo, hi) = a
                            .preview
                            .iter()
                            .flatten()
                            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
                        for j in 1..4 {
                            line(
                                &p,
                                b.left(),
                                b.top() + b.height() * j as f32 / 4.,
                                b.width(),
                            );
                        }
                        for (s, color) in a.preview.iter().zip(COLORS) {
                            let inner = b.shrink(15.);
                            let pts: Vec<Pos2> = s
                                .iter()
                                .enumerate()
                                .map(|(i, v)| {
                                    pos2(
                                        inner.left()
                                            + i as f32 * inner.width()
                                                / s.len().saturating_sub(1).max(1) as f32,
                                        inner.bottom()
                                            - (v - lo) * inner.height() / (hi - lo).max(0.01),
                                    )
                                })
                                .collect();
                            curve(&p, &pts, color);
                        }
                        if !l.list {
                            let i = match a.page {
                                Page::Analyze => 1,
                                Page::Trends => 2,
                                _ => 0,
                            };
                            cc.icon(i, pos2(x + 22., y + 154.), 15., FG);
                            text(
                                &p,
                                x + 36.,
                                y + 154.,
                                ["Explore", "Compare", "Trends"][i],
                                12.,
                                GOLD,
                            );
                            right(&p, x + w - 13., y + 154., format!("Saved {}", a.date), DIM);
                        }
                    }
                    fx.item(135.);
                    let left = x + if l.list { 230. } else { 13. };
                    let top = y + if l.list { 30. } else { h - 92. };
                    text(
                        &p,
                        left,
                        top,
                        address::fit(&p, &a.name(), 16., if l.list { w - 485. } else { w - 27. }),
                        16.,
                        FG,
                    );
                    let (_, lat, lon) = a.q.primary.info();
                    mono(
                        &p,
                        left,
                        top + 26.,
                        if locations {
                            format!("{lat:.6}° N, {lon:.6}° E")
                        } else if a.page == Page::Trends {
                            format!(
                                "{} – {}   ·   {}",
                                a.years[0], a.years[1], METRICS[a.metric]
                            )
                        } else {
                            format!("{} – {}   ·   {}", a.q.start, a.q.end, METRICS[a.metric])
                        },
                        MID,
                    );
                    fx.item(215.);
                    if cc.button(
                        ui,
                        r(
                            if l.list { x + w - 236. } else { left },
                            y + h - 45.,
                            if locations { 158. } else { 78. },
                            32.,
                        ),
                        Some(24),
                        if locations { "Open in Explore" } else { "Open" },
                        Kind::Normal,
                    ) {
                        open = Some(a.clone());
                    }
                    if cc.button(
                        ui,
                        r(x + w - 45., y + h - 45., 32., 32.),
                        Some(8),
                        "",
                        Kind::Plain,
                    ) {
                        remove = Some(id);
                    }
                }
            });
        if let Some(i) = remove {
            let old = l.items.remove(i);
            if let Err(e) = l.store() {
                l.items.insert(i, old);
                self.message = Some(Notice::Error(e));
            }
        }
        if let Some(item) = open {
            self.open_item(item, ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_honors_selection_cancellation_and_errors() {
        let mut state = State::new();
        state.page = Page::Analyze;
        state.export(|_| panic!("no report to export"));
        let report = data::example();
        state.query = report.query.into();
        state.report = Some(report);
        let dir = std::env::temp_dir().join(format!(
            "UCE-export-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("Київ і Львів 2025.csv");
        state.export(|suggested| {
            assert!(suggested.starts_with("UCE-") && suggested.ends_with(".csv"));
            Ok(None)
        });
        assert!(state.message.is_none());
        assert!(dir.read_dir().unwrap().next().is_none());
        state.export(|_| Err("Dialog error".into()));
        assert!(matches!(state.message.take(), Some(Notice::Error(_))));
        state.export(|_| Ok(Some(dir.join("missing").join("no.csv"))));
        assert!(matches!(state.message.take(), Some(Notice::Error(_))));
        state.export(|_| Ok(Some(file.clone())));
        assert!(
            matches!(state.message.take(), Some(Notice::Exported{path,rows:730,..}) if path == file)
        );
        let data = fs::read_to_string(&file).unwrap();
        assert_eq!(data.lines().count(), 731);
        assert!(data.contains("Lviv,") && data.contains("Kyiv,"));
        state.export(|_| Ok(None));
        assert!(state.message.is_none());
        assert_eq!(fs::read_to_string(&file).unwrap(), data);
        state.page = Page::Trends;
        let report = data::archived_trend();
        state.trends.city = Some(report.query.primary);
        state.trends.set_report(report);
        state.trends.years = [2024, 2024];
        state.export(|_| Ok(Some(file.clone())));
        assert!(
            matches!(state.message.take(), Some(Notice::Exported{path,rows:366,..}) if path == file)
        );
        let data = fs::read_to_string(&file).unwrap();
        assert_eq!(data.lines().count(), 367);
        assert!(data.lines().skip(1).all(|row| row.contains(",2024-")));
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn search_hint_and_typed_text_share_the_icon_centerline() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        app.state.page = Page::Saved;
        app.state.library = Library::default();
        let mut frame = |time, events| {
            let input = RawInput {
                screen_rect: Some(r(0., 0., 1440., 900. + window::HEIGHT)),
                time: Some(time),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| app.frame(ctx))
        };
        let center = |out: FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos.y + t.galley.size().y / 2.)
                    }
                    _ => None,
                })
                .unwrap()
        };
        frame(0., vec![]);
        let pos = pos2(1150., 78. + window::HEIGHT);
        let hint = center(
            frame(2., vec![Event::PointerMoved(pos)]),
            "Search studies and locations",
        );
        for pressed in [true, false] {
            frame(
                if pressed { 2.1 } else { 2.2 },
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        let typed = center(frame(2.3, vec![Event::Text("Київ".into())]), "Київ");
        for y in [hint, typed] {
            assert!((y - 78. - window::HEIGHT).abs() < 1., "search center {y}");
        }
    }
    fn saved_item(q: Query) -> Item {
        Item {
            page: Page::Explore,
            q,
            location: false,
            metric: 0,
            aggregation: 1,
            base: [1991, 2020],
            years: [1996, 2025],
            season: 0,
            date: "20.01.2026".into(),
            preview: vec![vec![4., 8.]],
            mode: Mode::Monthly,
            addresses: [Some("площа Ринок 1, Львів".into()), None],
        }
    }

    #[test]
    fn saved_tabs_stay_centered_while_toolbar_items_appear() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            art: Art::new(&ctx),
            state: State::new(),
        };
        app.state.page = Page::Saved;
        app.state.library = Library::default();
        let mut study = saved_item(data::example().query);
        study.addresses = [None, None];
        app.state.library.items.push(study);
        let mut drift = 0_f32;
        let mut thumb_drift = 0_f32;
        for (pass, (width, tab)) in [(1440., 0), (1680., 1), (1440., 0)].into_iter().enumerate() {
            app.state.shown_page = Some(Page::Analyze);
            app.state.library.tab = tab;
            for frame in 0..=45 {
                let out = ctx.run(
                    RawInput {
                        screen_rect: Some(r(0., 0., width, 900. + window::HEIGHT)),
                        time: Some(pass as f64 + frame as f64 / 60.),
                        ..Default::default()
                    },
                    |ctx| app.frame(ctx),
                );
                if frame < 5 {
                    continue;
                }
                let find = |width: f32| {
                    out.shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            Shape::Rect(b)
                                if (b.rect.center().y - 139. - window::HEIGHT).abs() < 3.
                                    && (width * 0.96..=width + 0.01).contains(&b.rect.width())
                                    && b.rect.left() < 470. =>
                            {
                                Some(b.rect)
                            }
                            _ => None,
                        })
                        .unwrap()
                };
                let bar = find(300.);
                let thumb = find(144.);
                drift = drift.max((bar.center().x - 320.).abs());
                let expected = bar.left() + (76. + 146. * tab as f32) * bar.width() / 300.;
                thumb_drift = thumb_drift.max((thumb.center().x - expected).abs());
            }
        }
        assert!(
            drift < 0.1 && thumb_drift < 0.1,
            "bar {drift} px, thumb {thumb_drift} px"
        );

        // Switching deliberately should still slide the thumb, not snap it.
        let mut render = |time, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 1440., 900. + window::HEIGHT)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let pos = pos2(392., 139. + window::HEIGHT);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(3., vec![Event::PointerMoved(pos), button(true)]);
        render(3.03, vec![button(false)]);
        let thumb_x = |out: FullOutput| {
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Rect(b)
                        if b.rect.width() == 144.
                            && b.stroke.width > 0.
                            && (b.rect.center().y - 139. - window::HEIGHT).abs() < 1. =>
                    {
                        Some(b.rect.center().x)
                    }
                    _ => None,
                })
                .unwrap()
        };
        assert!((247. ..391.).contains(&thumb_x(render(3.12, vec![]))));
        assert!((thumb_x(render(3.4, vec![])) - 392.).abs() < 0.1);
    }

    #[test]
    fn saved_study_restores_both_points_and_reopens_at_street_scale() {
        let mut app = State::new();
        let mut report = data::example();
        report.query.primary = Location::point(49.84193, 24.03151);
        report.query.comparison = Some(Location::point(50.453221, 30.512345));
        let q = report.query;
        app.report = Some(report);
        let item = saved_item(q);
        let bytes = serde_json::to_vec(&item).unwrap();
        let restored: Item = serde_json::from_slice(&bytes).unwrap();
        assert!(restored.valid());
        app.open_item(restored, &Context::default());
        assert_eq!(app.query.request(), Some(q));
        assert_eq!(app.addresses.name(q.primary), "площа Ринок 1, Львів");
        assert_eq!(app.trends.city, Some(q.primary));
        assert!(app.current().is_some());
        assert!(app.camera.uv.width() < 0.001);
        assert!(app.camera.uv.contains(map::location_uv(q.primary)));
        assert!(app.chart.mode == Mode::Monthly);
    }
}
