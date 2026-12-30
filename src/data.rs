#[path = "climate_cache.rs"]
pub(crate) mod cache;
use chrono::NaiveDate;
use climate_core::{Period, analyze, period_averages, temperature_differences};
use std::time::Duration;

pub const CITIES: [(&str, f64, f64); 50] = [
    ("Kyiv", 50.4501, 30.5234),
    ("Lviv", 49.8397, 24.0297),
    ("Odesa", 46.4825, 30.7233),
    ("Kharkiv", 49.9935, 36.2304),
    ("Dnipro", 48.4647, 35.0462),
    ("Ternopil", 49.5535, 25.5948),
    ("Khmelnytskyi", 49.4229, 26.9871),
    ("Donetsk", 48.023, 37.80224),
    ("Zaporizhzhia", 47.85167, 35.11714),
    ("Sevastopol", 44.60795, 33.52134),
    ("Mykolaiv", 46.97625, 31.99296),
    ("Vinnytsia", 49.2322, 28.46871),
    ("Luhansk", 48.56814, 39.30553),
    ("Simferopol", 44.95719, 34.11079),
    ("Chernihiv", 51.50541, 31.28656),
    ("Poltava", 49.58925, 34.55367),
    ("Cherkasy", 49.44452, 32.05738),
    ("Chernivtsi", 48.29045, 25.93241),
    ("Zhytomyr", 50.26235, 28.67913),
    ("Sumy", 50.91741, 34.79906),
    ("Rivne", 50.62036, 26.23695),
    ("Ivano-Frankivsk", 48.92312, 24.71248),
    ("Kropyvnytskyi", 48.50834, 32.26618),
    ("Lutsk", 50.75784, 25.35024),
    ("Uzhhorod", 48.6242, 22.2947),
    ("Kherson", 46.63695, 32.61458),
    ("Kryvyi Rih", 47.90572, 33.39404),
    ("Mariupol", 47.09514, 37.54131),
    ("Kerch", 45.35675, 36.47542),
    ("Kremenchuk", 49.06253, 33.40484),
    ("Bila Tserkva", 49.7994, 30.1165),
    ("Melitopol", 46.84735, 35.38196),
    ("Berdiansk", 46.75578, 36.78815),
    ("Mukachevo", 48.44248, 22.718),
    ("Konotop", 51.23251, 33.2004),
    ("Uman", 48.7501, 30.21944),
    ("Bakhmut", 48.59419, 37.99886),
    ("Yalta", 44.50218, 34.16624),
    ("Drohobych", 49.35196, 23.51121),
    ("Izmail", 45.35058, 28.83751),
    ("Kovel", 51.21548, 24.70077),
    ("Nizhyn", 51.04772, 31.88844),
    ("Kamianets-Podilskyi", 48.67882, 26.58516),
    ("Kramatorsk", 48.73106, 37.56779),
    ("Sloviansk", 48.84974, 37.59739),
    ("Nikopol", 47.56826, 34.39126),
    ("Pavlohrad", 48.53214, 35.86878),
    ("Siverskodonetsk", 48.94414, 38.48754),
    ("Berdychiv", 49.89421, 28.58236),
    ("Feodosiia", 45.03199, 35.38153),
];
pub const LABELS: [&str; CITIES.len()] = [
    "Київ",
    "Львів",
    "Одеса",
    "Харків",
    "Дніпро",
    "Тернопіль",
    "Хмельницький",
    "Донецьк",
    "Запоріжжя",
    "Севастополь",
    "Миколаїв",
    "Вінниця",
    "Луганськ",
    "Сімферополь",
    "Чернігів",
    "Полтава",
    "Черкаси",
    "Чернівці",
    "Житомир",
    "Суми",
    "Рівне",
    "Івано-Франківськ",
    "Кропивницький",
    "Луцьк",
    "Ужгород",
    "Херсон",
    "Кривий Ріг",
    "Маріуполь",
    "Керч",
    "Кременчук",
    "Біла Церква",
    "Мелітополь",
    "Бердянськ",
    "Мукачево",
    "Конотоп",
    "Умань",
    "Бахмут",
    "Ялта",
    "Дрогобич",
    "Ізмаїл",
    "Ковель",
    "Ніжин",
    "Кам’янець-Подільський",
    "Краматорськ",
    "Слов’янськ",
    "Нікополь",
    "Павлоград",
    "Сіверськодонецьк",
    "Бердичів",
    "Феодосія",
];

// Stable indices are stored in saved studies. Append new cities instead of sorting this table.
pub fn short_name(name: &str) -> &str {
    match name {
        "Kamianets-Podilskyi" => "Kamianets-P.",
        "Ivano-Frankivsk" => "Ivano-Fr.",
        "Siverskodonetsk" => "Siverskod.",
        "Kropyvnytskyi" => "Kropyvn.",
        "Khmelnytskyi" => "Khmelnyts.",
        "Zaporizhzhia" => "Zaporizh.",
        _ => name,
    }
}

// Untagged city indices preserve existing saved studies. Integer microdegrees
// make a clicked point stable across serialization and comparisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Location {
    City(usize),
    Point { lat: i32, lon: i32 },
}
impl Location {
    pub fn point(lat: f64, lon: f64) -> Self {
        Self::Point {
            lat: (lat * 1e6).round() as i32,
            lon: (lon * 1e6).round() as i32,
        }
    }
    pub fn valid(self) -> bool {
        match self {
            Self::City(i) => i < CITIES.len(),
            Self::Point { lat, lon } => {
                (-85000000..=85000000).contains(&lat) && (-180000000..=180000000).contains(&lon)
            }
        }
    }
    pub fn in_ukraine(self) -> bool {
        match self {
            Self::City(_) => self.valid(),
            Self::Point { lat, lon } => crate::border::contains(lat, lon),
        }
    }
    pub fn info(self) -> (&'static str, f64, f64) {
        match self {
            Self::City(i) => CITIES[i],
            Self::Point { lat, lon } => ("Point A", lat as f64 / 1e6, lon as f64 / 1e6),
        }
    }
    pub fn display(self) -> String {
        match self {
            Self::City(i) => crate::locale::city(i).into(),
            Self::Point { .. } => {
                let (_, lat, lon) = self.info();
                crate::locale::coords(lat, lon, 5)
            }
        }
    }
    pub fn custom(self) -> bool {
        matches!(self, Self::Point { .. })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Query {
    pub primary: Location,
    pub comparison: Option<Location>,
    pub start: NaiveDate,
    pub end: NaiveDate,
}
// Forms can be empty. Only complete requests reach NASA or saved.json.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub primary: Option<Location>,
    pub comparison: Option<Location>,
    pub start: NaiveDate,
    pub end: NaiveDate,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            primary: None,
            comparison: None,
            start: "2025-01-01".parse().unwrap(),
            end: "2025-12-31".parse().unwrap(),
        }
    }
}
impl From<Query> for Selection {
    fn from(q: Query) -> Self {
        Self {
            primary: Some(q.primary),
            comparison: q.comparison,
            start: q.start,
            end: q.end,
        }
    }
}
impl Selection {
    pub fn request(self) -> Option<Query> {
        Some(Query {
            primary: self.primary?,
            comparison: self.comparison,
            start: self.start,
            end: self.end,
        })
    }
}
pub type Points = Vec<(NaiveDate, Option<f64>)>;
pub struct Summary {
    pub avg: f64,
    pub min: (f64, String),
    pub max: (f64, String),
    pub freezing: usize,
    pub count: usize,
}
pub struct CityData {
    pub stale: bool,
    pub name: &'static str,
    pub stats: Option<Summary>,
    pub daily: Points,
    pub weekly: Points,
    pub monthly: Points,
    pub extra: [Points; 4],
}
pub struct Report {
    pub query: Query,
    pub cities: Vec<CityData>,
    pub difference: Points,
}

#[cfg(test)]
fn parse(body: &str, q: Query) -> Result<Vec<(String, Option<f64>)>, String> {
    let json: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid NASA response: {e}"))?;
    readings(&json, q)
}
fn readings(json: &serde_json::Value, q: Query) -> Result<Vec<(String, Option<f64>)>, String> {
    let values = json
        .pointer("/properties/parameter/T2M")
        .and_then(|v| v.as_object())
        .ok_or("NASA response has no T2M series")?;
    let mut readings = Vec::new();
    for (key, v) in values {
        if key.len() != 8 || !key.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("Invalid date {key}"));
        }
        let date =
            NaiveDate::parse_from_str(key, "%Y%m%d").map_err(|_| format!("Invalid date {key}"))?;
        if !(q.start..=q.end).contains(&date) {
            continue;
        }
        let value = if v.is_null() {
            None
        } else {
            let t = v.as_f64().ok_or("Invalid temperature")?;
            (t != -999.).then_some(t)
        };
        readings.push((key.clone(), value));
    }
    Ok(readings)
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Problem {
    Connection,
    Timeout,
    Http(u16),
    InvalidResponse,
    Empty,
    InvalidDates,
    InvalidLocation,
    Interrupted,
}

impl Problem {
    fn io(e: &std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => Self::Timeout,
            std::io::ErrorKind::InvalidData => Self::InvalidResponse,
            _ => Self::Connection,
        }
    }
    fn request(e: ureq::Error) -> Self {
        use std::error::Error;
        match e {
            ureq::Error::Status(code, _) => Self::Http(code),
            ureq::Error::Transport(t) => {
                let mut cause = t.source();
                while let Some(err) = cause {
                    if let Some(io) = err.downcast_ref::<std::io::Error>() {
                        return Self::io(io);
                    }
                    cause = err.source();
                }
                Self::Connection
            }
        }
    }
}

#[derive(Debug)]
pub struct LoadError(pub Option<Location>, pub Problem);

fn fetch(city: Location, q: Query) -> Result<String, Problem> {
    let (_, lat, lon) = city.info();
    let url = format!(
        "https://power.larc.nasa.gov/api/temporal/daily/point?parameters=T2M,PRECTOTCORR,WS2M,ALLSKY_SFC_SW_DWN,RH2M&community=RE&longitude={lon}&latitude={lat}&start={}&end={}&format=JSON",
        q.start.format("%Y%m%d"),
        q.end.format("%Y%m%d")
    );
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .build()
        .get(&url)
        .timeout(Duration::from_secs(60))
        .call()
        .map_err(Problem::request)?
        .into_string()
        .map_err(|e| Problem::io(&e))
}

fn city_data(city: Location, q: Query, body: &str) -> Result<CityData, String> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let readings = readings(&json, q)?;
    let raw: Vec<_> = readings.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let date_label = |key: &str| format!("{}.{}.{}", &key[6..], &key[4..6], &key[..4]);
    let stats = analyze(&raw).ok().map(|s| Summary {
        avg: s.average_temperature,
        min: (
            s.minimum_temperature,
            date_label(s.minimum_temperature_date),
        ),
        max: (
            s.maximum_temperature,
            date_label(s.maximum_temperature_date),
        ),
        count: s.days_with_data,
        freezing: s.below_freezing_days,
    });
    let mut daily: Points = q
        .start
        .iter_days()
        .take_while(|d| *d <= q.end)
        .map(|d| (d, None))
        .collect();
    for (key, val) in &raw {
        let date = NaiveDate::parse_from_str(key, "%Y%m%d").map_err(|e| e.to_string())?;
        daily[(date - q.start).num_days() as usize].1 = *val;
    }
    let averages = |period| {
        let mut data = period_averages(&raw, period).map_err(|e| e.to_string())?;
        data.sort_by_key(|p| p.0);
        Ok::<_, String>(data)
    };

    // Format each date only once, even for multi-decade trend reports.
    let series = ["PRECTOTCORR", "WS2M", "ALLSKY_SFC_SW_DWN", "RH2M"]
        .map(|name| &json["properties"]["parameter"][name]);
    let mut extra: [Points; 4] = std::array::from_fn(|_| Vec::with_capacity(daily.len()));
    for &(date, _) in &daily {
        let key = date.format("%Y%m%d").to_string();
        for (points, values) in extra.iter_mut().zip(series) {
            points.push((date, values[key.as_str()].as_f64().filter(|v| *v != -999.)));
        }
    }
    Ok(CityData {
        stale: false,
        extra,
        name: city.info().0,
        stats,
        daily,
        weekly: averages(Period::Week)?,
        monthly: averages(Period::Month)?,
    })
}

impl Query {
    pub fn load(self) -> Result<Report, LoadError> {
        let generation = cache::generation();
        self.assemble(|loc, q| {
            let bundled =
                |body: &str| city_data(loc, q, body).map_err(|_| Problem::InvalidResponse);
            // Bundled NASA POWER snapshots match these exact location-period pairs.
            if q.start.to_string() == "2025-01-01" && q.end.to_string() == "2025-12-31" {
                match loc {
                    Location::City(0) => return bundled(include_str!("../assets/kyiv.json")),
                    Location::City(1) => return bundled(include_str!("../assets/lviv.json")),
                    _ => {}
                }
            }
            if loc == Location::City(1)
                && q.start.to_string() == "1991-01-01"
                && q.end.to_string() == "2025-12-31"
            {
                return bundled(include_str!("../assets/trend.json"));
            }
            cache::load(&crate::library::dir(), generation, loc, q, || fetch(loc, q))
        })
    }
    pub(crate) fn build(
        self,
        source: impl Fn(Location, Query) -> Result<String, Problem>,
    ) -> Result<Report, LoadError> {
        self.assemble(|loc, q| {
            city_data(loc, q, &source(loc, q)?).map_err(|_| Problem::InvalidResponse)
        })
    }
    fn assemble(
        self,
        source: impl Fn(Location, Query) -> Result<CityData, Problem>,
    ) -> Result<Report, LoadError> {
        if self.start > self.end {
            return Err(LoadError(None, Problem::InvalidDates));
        }
        let load = |i: Location| source(i, self).map_err(|e| LoadError(Some(i), e));
        if !self.primary.in_ukraine() || self.comparison.is_some_and(|v| !v.in_ukraine()) {
            return Err(LoadError(None, Problem::InvalidLocation));
        }
        let first = load(self.primary)?;
        if first.stats.is_none() {
            return Err(LoadError(Some(self.primary), Problem::Empty));
        }
        let mut cities = vec![first];
        let mut difference = vec![];
        if let Some(i) = self.comparison {
            let mut second = load(i)?;
            if i.custom() {
                second.name = "Point B";
            }
            difference = temperature_differences(&cities[0].daily, &second.daily);
            cities.push(second);
        }
        Ok(Report {
            query: self,
            cities,
            difference,
        })
    }
}

pub fn example() -> Report {
    Query {
        primary: crate::data::Location::City(1),
        comparison: Some(crate::data::Location::City(0)),
        start: "2025-01-01".parse().unwrap(),
        end: "2025-12-31".parse().unwrap(),
    }
    .build(|i, _| {
        Ok(if i == Location::City(1) {
            include_str!("../assets/lviv.json")
        } else {
            include_str!("../assets/kyiv.json")
        }
        .into())
    })
    .unwrap()
}
pub fn archived_trend() -> Report {
    Query {
        primary: crate::data::Location::City(1),
        comparison: None,
        start: "1991-01-01".parse().unwrap(),
        end: "2025-12-31".parse().unwrap(),
    }
    .build(|_, _| Ok(include_str!("../assets/trend.json").into()))
    .unwrap()
}
pub const METRICS: [&str; 4] = ["Temperature", "Precipitation", "Wind", "Solar energy"];
pub const UNITS: [&str; 4] = ["°C", "mm/day", "m/s", "kWh/m²/day"];
impl CityData {
    pub fn series(&self, idx: usize) -> &Points {
        if idx == 0 {
            &self.daily
        } else {
            &self.extra[idx - 1]
        }
    }
}
pub fn mean(points: &Points) -> Option<f64> {
    let (sum, n) = points
        .iter()
        .filter_map(|x| x.1)
        .fold((0., 0), |(s, n), v| (s + v, n + 1));
    (n > 0).then(|| sum / n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn query() -> Query {
        Query {
            primary: crate::data::Location::City(0),
            comparison: Some(crate::data::Location::City(1)),
            start: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end: NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(),
        }
    }
    const A: &str =
        r#"{"properties":{"parameter":{"T2M":{"20240101":-1,"20240102":-999,"20240104":3}}}}"#;
    const B: &str = r#"{"properties":{"parameter":{"T2M":{"20240101":2,"20240102":null,"20240103":4,"20240104":1}}}}"#;
    #[test]
    fn daily_means_exclude_missing_days_and_zero_is_not_below_freezing() {
        let raw = r#"{"properties":{"parameter":{"T2M":{"20240101":0,"20240102":-999,"20240103":-1.2,"20240104":2.4}}}}"#;
        let city = city_data(Location::City(0), query(), raw).unwrap();
        let stats = city.stats.unwrap();
        assert_eq!(stats.count, 3);
        assert_eq!(stats.freezing, 1);
        assert_eq!(stats.min, (-1.2, "03.01.2024".into()));
        assert_eq!(stats.max, (2.4, "04.01.2024".into()));
    }
    #[test]
    fn comparison() {
        let r = query()
            .build(|i, _| Ok(if i == Location::City(0) { A } else { B }.into()))
            .unwrap();
        assert_eq!(r.cities[0].stats.as_ref().unwrap().count, 2);
        assert_eq!(r.cities[0].weekly[0].1, Some(1.));
        assert_eq!(
            r.difference.iter().map(|p| p.1).collect::<Vec<_>>(),
            [Some(3.), None, None, Some(-2.)]
        );
    }
    #[test]
    fn no_comparison_readings() {
        let r = query()
            .build(|i, _| {
                Ok(if i == Location::City(0) {
                    A
                } else {
                    r#"{"properties":{"parameter":{"T2M":{}}}}"#
                }
                .into())
            })
            .unwrap();
        assert!(r.cities[1].stats.is_none());
        assert!(r.difference.iter().all(|p| p.1.is_none()));
    }
    #[test]
    fn load_distinguishes_timeout_empty_and_malformed() {
        assert_eq!(
            Problem::io(&std::io::ErrorKind::TimedOut.into()),
            Problem::Timeout
        );
        assert_eq!(
            Problem::io(&std::io::ErrorKind::NotConnected.into()),
            Problem::Connection
        );
        for (body, expected) in [
            (
                r#"{"properties":{"parameter":{"T2M":{"20240101":-999}}}}"#,
                Problem::Empty,
            ),
            ("{}", Problem::InvalidResponse),
            ("not JSON", Problem::InvalidResponse),
        ] {
            let LoadError(place, problem) = query().build(|_, _| Ok(body.into())).err().unwrap();
            assert_eq!(place, Some(query().primary));
            assert_eq!(problem, expected);
        }
    }
    #[test]
    fn rejects_invalid_data() {
        assert!(parse("{}", query()).is_err());
        assert!(
            parse(
                r#"{"properties":{"parameter":{"T2M":{"20240230":1}}}}"#,
                query()
            )
            .is_err()
        );
        let mut q = query();
        q.end = q.start - chrono::Days::new(1);
        assert!(q.build(|_, _| panic!()).is_err());
    }
    #[test]
    #[ignore = "requires NASA POWER network access"]
    fn live() {
        let r = query().load().unwrap();
        assert!(r.difference.iter().any(|p| p.1.is_some()));
    }

    #[test]
    #[ignore = "NASA network access"]
    fn live_map_cities() {
        let q = Query {
            primary: crate::data::Location::City(24),
            comparison: Some(crate::data::Location::City(13)),
            start: "2025-01-01".parse().unwrap(),
            end: "2025-01-07".parse().unwrap(),
        };
        let report = q.load().unwrap();
        for (i, name) in ["Uzhhorod", "Simferopol"].into_iter().enumerate() {
            assert_eq!(report.cities[i].name, name);
            assert_eq!(report.cities[i].stats.as_ref().unwrap().count, 7);
            for k in 0..5 {
                assert!(mean(report.cities[i].series(k)).is_some());
            }
        }
    }

    #[test]
    fn legacy_city_ids_and_custom_points() {
        let mut q = query();
        let old = serde_json::to_value(q).unwrap();
        assert_eq!(old["primary"], 0);
        assert_eq!(old["comparison"], 1);
        assert_eq!(serde_json::from_value::<Query>(old).unwrap(), q);
        q.primary = Location::point(49.84193, 24.03151);
        q.comparison = Some(Location::point(49.841939, 24.031531));
        let copy: Query = serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
        assert_eq!(copy, q);
        let report = copy
            .build(|place, _| Ok(if place == q.primary { A } else { B }.into()))
            .unwrap();
        assert_eq!(report.difference[0].1, Some(3.));
        assert_eq!(report.cities[1].name, "Point B");
        q.primary = Location::point(91., 24.);
        assert!(q.build(|_, _| panic!()).is_err());
    }
    #[test]
    #[ignore = "requires NASA POWER network access"]
    fn live_arbitrary_point() {
        let q = Query {
            primary: Location::point(49.84193, 24.03151),
            comparison: None,
            start: "2025-01-01".parse().unwrap(),
            end: "2025-01-07".parse().unwrap(),
        };
        let report = q.load().unwrap();
        assert_eq!(report.query, q);
        assert_eq!(report.cities[0].stats.as_ref().unwrap().count, 7);
        for k in 0..5 {
            assert!(mean(report.cities[0].series(k)).is_some());
        }
    }
}
