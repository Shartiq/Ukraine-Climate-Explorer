//! Photon address lookup. Queries run on explicit submit, or after a map
//! selection settles. Reverse lookups never move the selected coordinates.
use super::*;
use serde::Deserialize;
use std::{collections::HashMap, time::Duration};

#[derive(Deserialize)]
struct FeatureCollection {
    features: Vec<Feature>,
}
#[derive(Deserialize)]
struct Feature {
    geometry: Geometry,
    properties: HashMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
struct Geometry {
    coordinates: [f64; 2],
}

#[derive(Clone, Debug)]
struct Hit {
    place: Location,
    label: String,
    scale: f32,
}
#[derive(Clone, PartialEq, Eq, Hash)]
enum Request {
    Search(String),
    Reverse(Location),
}
type ResultSet = Result<Vec<Hit>, &'static str>;
const NETWORK_ERROR: &str = "Address service unavailable. Check your connection and try again.";

fn parse(body: &str, req: &Request) -> ResultSet {
    let data: FeatureCollection = serde_json::from_str(body).map_err(|_| NETWORK_ERROR)?;
    let mut found = Vec::new();
    for feature in data.features {
        let [lon, lat] = feature.geometry.coordinates;
        let place = Location::point(lat, lon);
        if !place.in_ukraine() {
            continue;
        }
        let prop = |key: &str| {
            feature
                .properties
                .get(key)
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
        };
        let kind = prop("type");
        let name = prop("name");
        let mut road = prop("street");
        if road.is_empty() && kind == "street" {
            road = name;
        }
        let mut number = prop("housenumber");
        let mut city = prop("city");
        if matches!(kind, "city" | "locality" | "district") && !name.is_empty() {
            city = name;
        }
        let mut distance = 0.;
        if let Request::Reverse(point) = req {
            let (_, y, x) = point.info();
            distance = ((lat - y) * 111_320.).hypot((lon - x) * 111_320. * y.to_radians().cos());
            // Do not assign a distant building to a field or a nearby village.
            if distance > 55. {
                number = "";
            }
            if distance > 180. {
                road = "";
            }
            if distance > 5000. {
                continue;
            }
        }
        let mut title = road.to_owned();
        if !number.is_empty() && !road.is_empty() {
            title.push(' ');
            title.push_str(number);
        }
        let mut parts = vec![];
        for s in [
            title.as_str(),
            city,
            if city.is_empty() {
                prop("district")
            } else {
                ""
            },
            if road.is_empty() { prop("county") } else { "" },
            prop("state"),
        ] {
            if !s.is_empty() && !parts.contains(&s) {
                parts.push(s);
            }
        }
        if parts.is_empty()
            || (road.is_empty() && city.is_empty() && matches!(req, Request::Search(_)))
        {
            continue;
        }
        let scale = if !road.is_empty() && !number.is_empty() {
            2400.
        } else if !road.is_empty() {
            550.
        } else {
            100.
        };
        let label = parts.join(", ");
        let rank = if scale == 2400. {
            0
        } else if scale == 550. {
            1
        } else {
            2
        };
        found.push((
            rank,
            distance,
            Hit {
                place,
                label,
                scale,
            },
        ));
    }
    if matches!(req, Request::Reverse(_)) {
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        found.truncate(1);
    }
    let mut labels = std::collections::HashSet::new();
    Ok(found
        .into_iter()
        .map(|(_, _, hit)| hit)
        .filter(|h| labels.insert(h.label.to_lowercase()))
        .take(10)
        .collect())
}

fn lookup(req: &Request) -> ResultSet {
    let host =
        std::env::var("UCE_PHOTON_URL").unwrap_or_else(|_| "https://photon.komoot.io".into());
    let host = host.trim_end_matches('/');
    let request = match req {
        Request::Search(query) => ureq::get(&format!("{host}/api"))
            .query("q", query)
            .query("bbox", "22,44,40.3,52.5")
            .query("limit", "20"),
        Request::Reverse(place) => {
            if !place.in_ukraine() {
                return Ok(Vec::new());
            }
            let (_, lat, lon) = place.info();
            ureq::get(&format!("{host}/reverse"))
                .query("lat", &lat.to_string())
                .query("lon", &lon.to_string())
                .query("limit", "10")
        }
    };
    let body = request
        .set(
            "User-Agent",
            "UkraineClimateExplorer/1.0 (Windows desktop climate explorer)",
        )
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|_| NETWORK_ERROR)?
        .into_string()
        .map_err(|_| NETWORK_ERROR)?;
    parse(&body, req)
}

#[derive(Default)]
pub struct Addresses {
    names: HashMap<Location, String>,
    searches: HashMap<String, ResultSet>,
    running: Option<(Request, Receiver<ResultSet>)>,
    submitted: Option<String>,
    next: f64,
    selected: [Option<Location>; 3],
    settled: f64,
    pub outside_until: f64,
}
impl Addresses {
    pub fn remember(&mut self, place: Location, label: String) {
        if place.custom() && !label.is_empty() {
            self.names.insert(place, label);
        }
    }
    pub fn saved(&self, place: Location) -> Option<String> {
        self.names.get(&place).filter(|s| !s.is_empty()).cloned()
    }
    pub fn name(&self, place: Location) -> String {
        if !place.custom() {
            return place.display();
        }
        match self.names.get(&place) {
            Some(label) if !label.is_empty() => {
                let clean = label.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
                if clean.is_empty() {
                    place.display()
                } else {
                    clean.to_owned()
                }
            }
            Some(_) => place.display(),
            None => tr("Finding address…").into(),
        }
    }
    pub fn label(&self, place: Location) -> String {
        let name = self.name(place);
        name.split(", ").next().unwrap_or(&name).to_owned()
    }
    pub fn submit(&mut self, query: String) {
        if self.searches.get(&query).is_some_and(Result::is_err) {
            self.searches.remove(&query);
        }
        self.submitted = Some(query);
    }
    pub fn retry_if_missing(&mut self, place: Location) {
        if self.names.get(&place).is_some_and(String::is_empty) {
            self.names.remove(&place);
        }
    }
    pub fn clear(&mut self) {
        self.submitted = None;
    }
    pub fn poll(&mut self, ctx: &Context, q: Selection, trend: Option<Location>) {
        let now = ctx.input(|i| i.time);
        let selected = [q.primary, q.comparison, trend];
        if selected != self.selected {
            self.selected = selected;
            self.settled = now + 0.35;
        }
        if let Some((_, rx)) = &self.running {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(_) => Err(NETWORK_ERROR),
                Ok(r) => r,
            };
            match self.running.take().unwrap().0 {
                Request::Search(s) => {
                    self.searches.insert(s, result);
                }
                Request::Reverse(place) => {
                    let name = result
                        .ok()
                        .and_then(|hits| hits.into_iter().next())
                        .map(|h| h.label)
                        .unwrap_or_default();
                    self.names.entry(place).or_insert(name);
                }
            }
        }
        let (req, when) = if let Some(s) = &self.submitted
            && !self.searches.contains_key(s)
        {
            (Request::Search(s.clone()), self.next)
        } else if let Some(place) = selected
            .into_iter()
            .flatten()
            .find(|p| p.custom() && !self.names.contains_key(p))
        {
            (Request::Reverse(place), self.next.max(self.settled))
        } else {
            return;
        };
        if now < when {
            ctx.request_repaint_after(Duration::from_secs_f64(when - now));
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.running = Some((req.clone(), rx));
        self.next = now + 1.05;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(lookup(&req));
            ctx.request_repaint();
        });
    }
}

// Keep the house number visible when fitting long street names.
pub fn fit(p: &Painter, label: &str, size: f32, width: f32) -> String {
    let fits = |s: &str| p.layout_no_wrap(s.into(), font(size), tone().ink).size().x <= width;
    if fits(label) {
        return label.to_owned();
    }
    let (head, suffix) = label
        .rsplit_once(' ')
        .filter(|(_, s)| s.starts_with(|c: char| c.is_ascii_digit()) && s.len() < 14)
        .map_or((label, String::new()), |(s, n)| (s, format!(" {n}")));
    let mut part = head.chars().take(80).collect::<String>();
    loop {
        let text = format!("{}…{}", part.trim_end(), suffix);
        if fits(&text) {
            return text;
        }
        if part.pop().is_none() {
            return "…".into();
        }
    }
}

impl State {
    fn choose_hit(&mut self, menu: Menu, hit: Hit) {
        let place = hit.place;
        if !place.in_ukraine() {
            return;
        }
        self.addresses.remember(place, hit.label);
        match menu {
            Menu::TrendCity => {
                self.trends.city = Some(place);
                self.trends.zoom = Default::default();
            }
            Menu::Compare => {
                self.query.comparison = Some(place);
            }
            _ => self.query_select(place),
        }
        if menu != Menu::TrendCity {
            self.camera.locate(place, self.compact, hit.scale);
        }
    }

    pub fn address_picker(&mut self, ui: &mut Ui, menu: Menu) -> bool {
        let width = ui.available_width();
        let height = ui.available_height().min(392.);
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(8., 6.);
        ui.visuals_mut().extreme_bg_color = tone().paper;
        ui.visuals_mut().hyperlink_color = tone().mute;
        ui.visuals_mut().selection.stroke.color = tone().a;
        ui.label(
            RichText::new(tr("Ukraine  ·  City, village, street or house number"))
                .size(12.)
                .color(tone().mute),
        );
        let mut submit = false;
        ui.horizontal(|ui| {
            let p = ui.painter().clone();
            let background = p.add(Shape::Noop);
            let margin = Margin::symmetric(11, 10);
            let field = ui.add_sized(
                [width - 94., 38.],
                TextEdit::singleline(&mut self.city_search)
                    .frame(false)
                    .margin(margin)
                    .font(font(13.))
                    .char_limit(180)
                    .hint_text(RichText::new("Львів, площа Ринок, 1").color(tone().soft)),
            );
            // egui 0.31 returns the text bounds without the input padding.
            let input = field.rect + margin;
            p.set(
                background,
                control(&p, input, &field, Kind::Normal, false).0,
            );
            if field.changed() {
                self.addresses.clear();
            }
            if ui.is_enabled() && self.city_search.is_empty() && !field.has_focus() {
                field.request_focus();
            }
            submit =
                ui.is_enabled() && field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let (rect, res) = ui.allocate_exact_size(vec2(86., 38.), Sense::click());
            let res = res.on_hover_cursor(CursorIcon::PointingHand);
            let (shape, ink) = control(&p, rect, &res, Kind::Gold, false);
            p.add(shape);
            center(&p, rect.center(), "Search", 13., ink);
            submit |= res.clicked();
        });
        let query = self.city_search.trim().to_lowercase();
        if submit && !query.is_empty() {
            self.addresses.submit(query.clone());
            ui.ctx().request_repaint();
        }
        let extra = menu == Menu::Compare
            || (menu == Menu::TrendCity && self.query.primary.is_some_and(Location::custom));
        let before = self.camera.uv;
        let mut choice = None;
        let mut done = false;
        if menu == Menu::Compare && location_row(ui, self.query.comparison.is_none(), tr("None")) {
            self.query.comparison = None;
            return true;
        }
        if menu == Menu::TrendCity
            && let Some(point) = self.query.primary.filter(|v| v.custom())
            && location_row(
                ui,
                self.trends.city == self.query.primary,
                &self.addresses.name(point),
            )
        {
            self.trends.city = self.query.primary;
            self.trends.zoom = Default::default();
            return true;
        }
        let scroll = ScrollArea::vertical()
            .id_salt((&query, self.addresses.submitted.is_some()))
            .max_height(height - 113. - if extra { 40. } else { 0. })
            .auto_shrink([false, false]);
        scroll.show(ui, |ui| {
            ui.set_width(width - 12.);
            if let Some(s) = &self.addresses.submitted {
                match self.addresses.searches.get(s) {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(tr("Searching Ukraine…"));
                        });
                    }
                    Some(Err(e)) => {
                        ui.colored_label(tone().hot, tr(e));
                    }
                    Some(Ok(hits)) => {
                        if hits.is_empty() {
                            ui.label(tr("No matches in Ukraine. Try adding the region."));
                        }
                        for hit in hits {
                            let enabled =
                                menu != Menu::Compare || self.query.primary != Some(hit.place);
                            let (area, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 54.),
                                if enabled {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            let p = ui.painter();
                            let selected = match menu {
                                Menu::Compare => self.query.comparison,
                                Menu::TrendCity => self.trends.city,
                                _ => self.query.primary,
                            } == Some(hit.place);
                            let ink = if enabled {
                                dropdown::highlight(
                                    p,
                                    area,
                                    &response.clone().on_hover_cursor(CursorIcon::PointingHand),
                                    selected,
                                )
                            } else {
                                tone().soft
                            };
                            let (a, b) = hit
                                .label
                                .split_once(", ")
                                .unwrap_or((&hit.label, "Україна"));
                            let x = area.left() + 12.;
                            let w = area.width() - 47.;
                            text(p, x, area.top() + 17., fit(p, a, 14., w), 14., ink);
                            text(p, x, area.top() + 37., fit(p, b, 12., w), 12., tone().mute);
                            if !selected {
                                text(
                                    p,
                                    area.right() - 26.,
                                    area.center().y,
                                    "→",
                                    15.,
                                    tone().soft,
                                );
                            }
                            if response.clicked() && enabled {
                                choice = Some(hit.clone());
                            }
                        }
                    }
                }
            } else if !query.is_empty() {
                ui.label(RichText::new(tr("Press Enter to search addresses")).color(tone().a));
            }
            let mut indices: Vec<_> = (0..CITIES.len())
                .filter(|&i| {
                    (CITIES[i].0.to_lowercase().contains(&query)
                        || data::LABELS[i].to_lowercase().contains(&query))
                        && !(menu == Menu::Compare && self.query.primary == Some(Location::City(i)))
                })
                .collect();
            indices.sort_by_cached_key(|&i| locale::city_sort_key(i));
            if !indices.is_empty() {
                ui.separator();
                ui.colored_label(tone().mute, tr("Quick picks"));
            }
            for i in indices {
                let loc = Location::City(i);
                let selected = match menu {
                    Menu::Compare => self.query.comparison == Some(loc),
                    Menu::TrendCity => self.trends.city == Some(loc),
                    _ => self.query.primary == Some(loc),
                };
                if location_row(
                    ui,
                    selected,
                    &format!(
                        "{}  ·  {}",
                        locale::city(i),
                        if locale::uk() {
                            CITIES[i].0
                        } else {
                            data::LABELS[i]
                        }
                    ),
                ) {
                    match menu {
                        Menu::Compare => self.query.comparison = Some(loc),
                        Menu::TrendCity => {
                            self.trends.city = Some(loc);
                            self.trends.zoom = Default::default();
                        }
                        _ => self.select_city(loc),
                    }
                    done = true;
                }
            }
        });
        ui.separator();
        ui.hyperlink_to(
            "Photon  ·  © OpenStreetMap contributors",
            "https://www.openstreetmap.org/copyright",
        );
        if let Some(hit) = choice {
            self.choose_hit(menu, hit);
            done = true;
        }
        if done && self.page == Page::Explore {
            self.camera.transition_from(ui.ctx(), before, false);
        }
        done
    }
}

fn location_row(ui: &mut Ui, selected: bool, label: &str) -> bool {
    let (b, res) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(b) {
        let p = ui.painter();
        let ink = dropdown::highlight(p, b, &res, selected);
        text(
            p,
            b.left() + 12.,
            b.center().y,
            fit(p, label, 13., b.width() - 45.),
            13.,
            ink,
        );
    }
    res.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    const RESULTS: &str = r#"{"features":[
        {"geometry":{"coordinates":[24.03159,49.84195]},"properties":{"name":"Львів","type":"city","state":"Львівська область"}},
        {"geometry":{"coordinates":[24.03137,49.84181]},"properties":{"type":"house","housenumber":"1","street":"площа Ринок","city":"Львів"}},
        {"geometry":{"coordinates":[24.0314,49.84179]},"properties":{"type":"house","housenumber":"1","street":"площа Ринок","city":"Львів"}},
        {"geometry":{"coordinates":[28.86,47.01]},"properties":{"type":"city","name":"Chișinău"}},
        {"geometry":{"coordinates":[24.03141,49.84183]},"properties":{"type":"street","name":"площа Ринок","city":"Львів"}}
    ]}"#;
    #[test]
    fn filter_foreign_results_and_duplicates() {
        let hits = parse(RESULTS, &Request::Search("Львів".into())).unwrap();
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[1].label, "площа Ринок 1, Львів");
        assert_eq!(hits[2].label, "площа Ринок, Львів");
        assert!(parse("bad", &Request::Search("foo".into())).is_err());
    }
    #[test]
    fn prefer_nearby_address_and_omit_distant_numbers() {
        let at = |lat| parse(RESULTS, &Request::Reverse(Location::point(lat, 24.03151))).unwrap();
        assert_eq!(at(49.84193)[0].label, "площа Ринок 1, Львів");
        assert!(!at(49.8428)[0].label.contains('1'));
        assert!(at(50.).is_empty());
    }
    #[test]
    fn type_submit_and_choose_address() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = State::new();
        let query = "Львів, площа Ринок, 1";
        let request = Request::Search(query.to_lowercase());
        let mut hits = parse(RESULTS, &request).unwrap();
        let house = hits.remove(1);
        app.addresses
            .searches
            .insert(query.to_lowercase(), Ok(vec![house.clone()]));
        let frame = |app: &mut State, events| {
            let input = RawInput {
                screen_rect: Some(r(0., 0., 550., 540.)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    app.address_picker(ui, Menu::City);
                });
            });
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![Event::Text(query.into())]);
        assert!(app.addresses.submitted.is_none());
        frame(
            &mut app,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(app.addresses.submitted, Some(query.to_lowercase()));
        let pos = pos2(156., 103.);
        frame(&mut app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert_eq!(app.query.primary, Some(house.place));
        assert_eq!(app.addresses.name(house.place), house.label);
    }
    #[test]
    fn apply_search_result_in_each_picker() {
        let mut app = State::new();
        let hits = parse(RESULTS, &Request::Search("Львів".into())).unwrap();
        app.choose_hit(Menu::City, hits[1].clone());
        assert_eq!(app.query.primary, Some(hits[1].place));
        assert!(app.camera.uv.contains(map::location_uv(hits[1].place)));
        assert_eq!(
            app.addresses.name(app.query.primary.unwrap()),
            hits[1].label
        );
        app.choose_hit(Menu::Compare, hits[2].clone());
        assert_eq!(app.query.comparison, Some(hits[2].place));
        app.choose_hit(Menu::TrendCity, hits[0].clone());
        assert_eq!(app.trends.city, Some(hits[0].place));
    }
    #[test]
    #[ignore = "requires Photon network access"]
    fn live_address_search_and_reverse() {
        let hits = lookup(&Request::Search("львів, площа ринок, 1".into())).unwrap();
        assert!(
            hits.iter()
                .any(|h| h.label.to_lowercase().contains("ринок 1")),
            "{hits:?}"
        );
        std::thread::sleep(Duration::from_millis(1100));
        let hits = lookup(&Request::Reverse(Location::point(49.84193, 24.03151))).unwrap();
        assert!(hits[0].label.contains("Львів"), "{hits:?}");
    }
}
