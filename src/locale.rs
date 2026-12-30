//! Display preferences. Dates, quantities, coordinates and location IDs in
//! reports, saved studies and API requests stay in their original representation.
use super::*;
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::HashMap, sync::LazyLock};

type Messages = HashMap<&'static str, &'static str>;
static EN: LazyLock<Messages> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/en.json")).unwrap());
static UK: LazyLock<Messages> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/uk.json")).unwrap());
static SYSTEM_UK: LazyLock<bool> = LazyLock::new(|| {
    #[cfg(windows)]
    {
        // SAFETY: no arguments or handles; the result is a Windows LANGID.
        let lang = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        lang & 0x3ff == 0x22
    }
    #[cfg(not(windows))]
    std::env::var("LANG").is_ok_and(|l| l.starts_with("uk"))
});

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: usize, // Windows, English, Ukrainian
    pub date: usize,     // default, DMY, MDY, ISO
    pub decimal: usize,  // default, period, comma
    pub sunday: bool,
    pub units: units::Units,
    pub custom_units: Option<units::Units>,
    pub custom_active: bool,
    pub map: map::Options,
    pub interface: interface::Options,
}
thread_local! {
    static PREFS: Cell<Preferences> = Cell::new(Preferences::default());
}
pub fn prefs() -> Preferences {
    PREFS.get()
}
pub fn set(p: Preferences) {
    PREFS.set(p);
}
pub fn boot() {
    if cfg!(any(test, feature = "proof")) {
        set(Preferences {
            language: 1,
            ..Default::default()
        });
        return;
    }
    set(read_prefs(&library::dir()));
}
fn read_prefs(dir: &std::path::Path) -> Preferences {
    std::fs::read(dir.join("locale.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Preferences>(&bytes).ok())
        .map(|mut p| {
            if p.language >= 3 {
                p.language = 0;
            }
            if p.date >= 4 {
                p.date = 0;
            }
            if p.decimal >= 3 {
                p.decimal = 0;
            }
            p.map.validate();
            p.interface.validate();
            if !p.units.valid() {
                p.units = Default::default();
                p.custom_active = false;
            }
            p.custom_units = p.custom_units.filter(|u| u.valid());
            // Older files only stored the displayed units.
            if !matches!(p.units, units::Units::METRIC | units::Units::IMPERIAL) {
                p.custom_active = true;
            }
            if p.custom_active {
                p.custom_units = Some(p.units);
            }
            p
        })
        .unwrap_or_default()
}
pub fn save(p: Preferences) -> std::io::Result<()> {
    set(p);
    if cfg!(any(test, feature = "proof")) {
        return Ok(());
    }
    write_prefs(&library::dir(), p)
}
fn write_prefs(dir: &std::path::Path, p: Preferences) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    storage::atomic(&dir.join("locale.json"), &serde_json::to_vec(&p)?)
}
pub fn system_uk() -> bool {
    *SYSTEM_UK
}
pub fn uk() -> bool {
    match prefs().language {
        0 => !cfg!(test) && system_uk(),
        2 => true,
        _ => false,
    }
}
pub fn tr(s: &str) -> &str {
    if uk() {
        UK.get(s).or_else(|| EN.get(s)).copied().unwrap_or(s)
    } else {
        EN.get(s).copied().unwrap_or(s)
    }
}
pub fn msg(s: &str, args: &[&str]) -> String {
    let mut out = String::new();
    for (i, part) in tr(s).split('{').enumerate() {
        if i != 0
            && let Some((index, tail)) = part.split_once('}')
            && let Some(arg) = index.parse::<usize>().ok().and_then(|k| args.get(k))
        {
            out.push_str(arg);
            out.push_str(tail);
        } else {
            out.push_str(part);
        }
    }
    out
}
pub fn count(n: usize, one: &str, few: &str, many: &str) -> String {
    let word = if !uk() {
        if n == 1 { one } else { many }
    } else if (11..=14).contains(&(n % 100)) {
        many
    } else {
        match n % 10 {
            1 => one,
            2..=4 => few,
            _ => many,
        }
    };
    format!("{n} {}", tr(word))
}
pub fn days(n: usize) -> String {
    count(n, "day", "days.few", "days")
}
pub fn comma() -> bool {
    match prefs().decimal {
        0 => uk(),
        2 => true,
        _ => false,
    }
}
// Call only on numeric strings, never on addresses or translated prose.
pub fn number(v: String) -> String {
    if comma() { v.replace('.', ",") } else { v }
}
pub fn coords(lat: f64, lon: f64, d: usize) -> String {
    let (n, e) = if uk() {
        ("пн. ш.", "сх. д.")
    } else {
        ("N", "E")
    };
    format!(
        "{}° {n}   {}° {e}",
        number(format!("{lat:.d$}")),
        number(format!("{lon:.d$}"))
    )
}
pub fn month(i: usize) -> &'static str {
    tr([
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][i % 12])
}
pub fn month_title(d: NaiveDate) -> String {
    let m = tr([
        "January",
        "February",
        "March",
        "April",
        "May.full",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ][d.month0() as usize]);
    format!("{m} {}", d.year())
}
pub fn date(d: NaiveDate) -> String {
    let pattern = match prefs().date {
        2 => "%m/%d/%Y",
        3 => "%Y-%m-%d",
        1 => "%d.%m.%Y",
        _ if uk() => "%d.%m.%Y",
        _ => "%-d %b %Y",
    };
    d.format(pattern).to_string()
}
pub fn short_date(d: NaiveDate) -> String {
    d.format(match prefs().date {
        2 => "%m/%d",
        3 => "%m-%d",
        _ => "%d.%m",
    })
    .to_string()
}
pub fn stored_date(raw: &str) -> String {
    NaiveDate::parse_from_str(raw, "%d.%m.%Y")
        .map(date)
        .unwrap_or_else(|_| raw.into())
}
pub fn city(i: usize) -> &'static str {
    if uk() { data::LABELS[i] } else { CITIES[i].0 }
}
pub fn city_sort_key(i: usize) -> Vec<u32> {
    // Unicode code point order places І and Ї before А.
    let alphabet = "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя";
    let uk = uk();
    city(i)
        .to_lowercase()
        .chars()
        .map(|ch| {
            if uk {
                alphabet.find(ch).map_or(0, |idx| 1 + idx as u32)
            } else {
                ch as u32
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_preferences_and_recover_from_corrupt_file() {
        let dir = std::env::temp_dir().join(format!(
            "uce-locale-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        assert_eq!(read_prefs(&dir), Preferences::default());
        let p = Preferences {
            language: 2,
            date: 3,
            decimal: 1,
            sunday: true,
            units: units::Units::IMPERIAL,
            custom_units: Some(units::Units {
                wind: 1,
                ..Default::default()
            }),
            custom_active: false,
            interface: interface::Options {
                scale: 3,
                font: 2,
                speed: 160,
                tooltips: false,
                reduced: true,
                density: 2,
            },
            map: map::Options {
                language: 1,
                borders: false,
                sensitivity: 170,
                position: Some([0.3, 0.4, 9.]),
                ..Default::default()
            },
        };
        write_prefs(&dir, p).unwrap();
        assert_eq!(read_prefs(&dir), p);
        write_prefs(&dir, Preferences::default()).unwrap();
        assert_eq!(read_prefs(&dir), Preferences::default());
        let file = dir.join("locale.json");
        for legacy in [
            r#"{"language":2}"#,
            r#"{"language":2,"units":{"wind":999}}"#,
        ] {
            std::fs::write(&file, legacy).unwrap();
            let loaded = read_prefs(&dir);
            assert_eq!(loaded.language, 2);
            assert_eq!(loaded.units, units::Units::METRIC);
        }
        std::fs::write(&file, r#"{"units":{"wind":1}}"#).unwrap();
        let migrated = read_prefs(&dir);
        assert!(migrated.custom_active);
        assert_eq!(migrated.custom_units, p.custom_units);
        write_prefs(&dir, migrated).unwrap();
        assert_eq!(read_prefs(&dir), migrated);
        std::fs::write(&file, r#"{"custom_units":{"wind":99}}"#).unwrap();
        assert_eq!(read_prefs(&dir).custom_units, None);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(read_prefs(&dir), Preferences::default());
        std::fs::write(
            &file,
            r#"{"language":9,"date":1,"decimal":8,"sunday":true}"#,
        )
        .unwrap();
        assert_eq!(
            read_prefs(&dir),
            Preferences {
                date: 1,
                sunday: true,
                ..Default::default()
            }
        );
        std::fs::write(&file, r#"{"language":2,"date":4,"decimal":1}"#).unwrap();
        assert_eq!(
            read_prefs(&dir),
            Preferences {
                language: 2,
                decimal: 1,
                ..Default::default()
            }
        );
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn catalog_and_parameters_match() {
        assert_eq!(EN.len(), UK.len());
        for (key, english) in EN.iter() {
            let ukrainian = UK.get(key).unwrap_or_else(|| panic!("Missing {key}"));
            assert!(!ukrainian.is_empty());
            for placeholder in ["{0}", "{1}"] {
                assert_eq!(
                    english.matches(placeholder).count(),
                    ukrainian.matches(placeholder).count(),
                    "{key}"
                );
            }
        }
    }
    #[test]
    fn localized_dates_numbers_and_counts() {
        boot();
        let d = NaiveDate::from_ymd_opt(2025, 3, 21).unwrap();
        assert_eq!(date(d), "21 Mar 2025");
        assert_eq!(days(1), "1 day");
        assert_eq!(days(21), "21 days");
        let p = Preferences {
            language: 2,
            ..Default::default()
        };
        set(p);
        assert_eq!(month_title(d), "Березень 2025");
        assert_eq!(date(d), "21.03.2025");
        assert_eq!(number("21.0".into()), "21,0");
        assert_eq!(Location::City(0).display(), "Київ");
        assert!(city_sort_key(30) < city_sort_key(21));
        assert!(city_sort_key(21) < city_sort_key(0));
        assert_eq!(tr("Kyivska 12.4"), "Kyivska 12.4");
        for (n, s) in [
            (0, "0 днів"),
            (1, "1 день"),
            (3, "3 дні"),
            (5, "5 днів"),
            (11, "11 днів"),
            (14, "14 днів"),
            (21, "21 день"),
            (122, "122 дні"),
        ] {
            assert_eq!(days(n), s);
        }
        set(Preferences {
            date: 2,
            decimal: 1,
            ..p
        });
        assert_eq!(date(d), "03/21/2025");
        assert_eq!(short_date(d), "03/21");
        assert_eq!(number("21.0".into()), "21.0");
        set(Preferences {
            date: 3,
            decimal: 2,
            sunday: true,
            ..p
        });
        assert_eq!(stored_date("21.03.2025"), "2025-03-21");
        let text = serde_json::to_string(&prefs()).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&text).unwrap(), prefs());
        boot();
    }
}
