//! Presentation units. Reports, thresholds and saved selections stay in NASA units.
use crate::{locale, tr};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Units {
    pub temperature: usize,
    pub rain: usize,
    pub wind: usize,
    pub solar: usize,
}
pub const TEMPERATURE: [&str; 3] = ["°C", "°F", "K"];
pub const RAIN: [&str; 2] = ["mm", "in"];
pub const WIND: [&str; 3] = ["m/s", "km/h", "mph"];
pub const SOLAR: [&str; 2] = ["kWh/m²/day", "MJ/m²/day"];

pub fn current() -> Units {
    locale::prefs().units
}

impl Units {
    pub const METRIC: Self = Self {
        temperature: 0,
        rain: 0,
        wind: 0,
        solar: 0,
    };
    // Solar irradiation stays in kWh/m²/day in both presets.
    pub const IMPERIAL: Self = Self {
        temperature: 1,
        rain: 1,
        wind: 2,
        solar: 0,
    };

    pub fn valid(self) -> bool {
        self.temperature < TEMPERATURE.len()
            && self.rain < RAIN.len()
            && self.wind < WIND.len()
            && self.solar < SOLAR.len()
    }
    pub fn label(self, m: usize) -> &'static str {
        tr(match m {
            0 => TEMPERATURE[self.temperature],
            1 => RAIN[self.rain],
            2 => WIND[self.wind],
            3 => SOLAR[self.solar],
            _ => "%",
        })
    }
    pub fn daily_label(self, m: usize) -> &'static str {
        if m == 1 {
            tr(["mm/day", "in/day"][self.rain])
        } else {
            self.label(m)
        }
    }
    pub fn scale(self, m: usize) -> f64 {
        match m {
            0 if self.temperature == 1 => 1.8,
            1 if self.rain == 1 => 1. / 25.4,
            2 => [1., 3.6, 3600. / 1609.344][self.wind],
            3 if self.solar == 1 => 3.6,
            _ => 1.,
        }
    }
    pub fn offset(self, m: usize) -> f64 {
        if m == 0 {
            [0., 32., 273.15][self.temperature]
        } else {
            0.
        }
    }
    pub fn value(self, m: usize, v: f64) -> f64 {
        v * self.scale(m) + self.offset(m)
    }
    pub fn series(self, m: usize, mut points: Vec<(i32, f64)>) -> Vec<(i32, f64)> {
        let (scale, offset) = (self.scale(m), self.offset(m));
        if scale != 1. || offset != 0. {
            for (_, v) in &mut points {
                *v = *v * scale + offset;
            }
        }
        points
    }
    pub fn format(self, m: usize, v: f64) -> String {
        let digits = if m == 1 && self.rain == 1 { 2 } else { 1 };
        format!(
            "{} {}",
            locale::number(format!("{:.digits$}", self.value(m, v))),
            self.label(m)
        )
    }
    pub fn freezing(self) -> String {
        format!(
            "{} {}",
            locale::number(["0", "32", "273.15"][self.temperature].into()),
            self.label(0)
        )
    }
    pub fn wet_threshold(self) -> String {
        format!(
            "{} {}",
            locale::number(["1", "0.03937"][self.rain].into()),
            self.label(1)
        )
    }
    pub fn csv_header(self) -> String {
        if locale::uk() {
            let temp = TEMPERATURE[self.temperature];
            let rain = self.label(1);
            let wind = self.label(2).replace('/', "_");
            let energy = ["кВт·год", "МДж"][self.solar];
            format!(
                "\u{feff}Місце,Широта,Довгота,Дата,Температура_2м_{temp},Опади_{rain},Вітер_{wind},Сонячна_енергія_{energy}_м²,Вологість_відсотки\n"
            )
        } else {
            format!(
                "City,Latitude,Longitude,Date,T2M_{},Precip_{},Wind_{},Solar_{}_m2,Humidity_pct\n",
                ["C", "F", "K"][self.temperature],
                RAIN[self.rain],
                ["m_s", "km_h", "mph"][self.wind],
                ["kWh", "MJ"][self.solar]
            )
        }
    }
    pub fn csv_value(self, m: usize, v: f64) -> String {
        if self.scale(m) == 1. && self.offset(m) == 0. {
            return v.to_string();
        }
        format!("{:.8}", self.value(m, v))
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversions_preserve_deltas_and_thresholds() {
        let u = Units::IMPERIAL;
        let k = Units {
            temperature: 2,
            wind: 1,
            solar: 1,
            ..Default::default()
        };
        assert_eq!(u.value(0, 0.), 32.);
        assert_eq!(u.value(0, -40.), -40.);
        assert_eq!(k.value(0, 0.), 273.15);
        assert!((u.value(1, 25.4) - 1.).abs() < 1e-10);
        assert!((u.value(2, 0.44704) - 1.).abs() < 1e-10);
        assert_eq!(k.value(2, 10.), 36.);
        assert_eq!(k.value(3, 5.), 18.);
        assert_eq!(u.value(4, 79.), 79.);
        for units in [Units::METRIC, u, k] {
            let data = units.series(0, vec![(2020, -5.), (2021, -4.)]);
            assert!((data[1].1 - data[0].1 - units.scale(0)).abs() < 1e-10);
            assert_eq!(units.value(0, 0.), units.offset(0));
        }
    }
    #[test]
    fn csv_has_correct_units_and_unambiguous_numbers() {
        locale::boot();
        let u = Units::IMPERIAL;
        assert!(
            u.csv_header()
                .contains("T2M_F,Precip_in,Wind_mph,Solar_kWh_m2")
        );
        assert_eq!(u.csv_value(0, 10.), "50");
        assert_eq!(u.csv_value(1, 12.7), "0.5");
        locale::set(locale::Preferences {
            language: 2,
            decimal: 2,
            ..Default::default()
        });
        let k = Units {
            temperature: 2,
            wind: 1,
            solar: 1,
            ..Default::default()
        };
        assert!(
            k.csv_header()
                .contains("Температура_2м_K,Опади_мм,Вітер_км_год,Сонячна_енергія_МДж_м²")
        );
        assert_eq!(k.csv_value(0, 0.), "273.15");
        assert_eq!(k.freezing(), "273,15 K");
        locale::boot();
    }
}
