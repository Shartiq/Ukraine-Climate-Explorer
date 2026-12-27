use climate_core::{NoValidData, analyze, temperature_differences};
use climate_core::{Period, period_averages};

#[test]
fn matches_reference_periods() {
    let cases = include_str!("periods.tsv");
    assert!(!cases.is_empty());
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, input, weeks, months] = fields.as_slice() else {
            panic!("{line}")
        };
        for (period, expected) in [(Period::Week, weeks), (Period::Month, months)] {
            let result = period_averages(&series(input), period).unwrap();
            let expected = series(expected);
            assert_eq!(result.len(), expected.len(), "{name}");
            for ((date, value), (key, average)) in result.into_iter().zip(expected) {
                assert_eq!(date.format("%Y%m%d").to_string(), key, "{name}");
                assert_eq!(value, average, "{name}");
            }
        }
    }
}

fn series(input: &str) -> Vec<(&str, Option<f64>)> {
    if input == "[]" {
        return Vec::new();
    }
    input
        .split_terminator(',')
        .map(|pair| {
            let (date, value) = pair.split_once('=').unwrap();
            (date, (!value.is_empty()).then(|| value.parse().unwrap()))
        })
        .collect()
}

#[test]
fn matches_reference_temperature_differences() {
    let cases = include_str!("differences.tsv");
    assert!(!cases.is_empty());
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, primary, comparison, expected] = fields.as_slice() else {
            panic!("Invalid comparison case: {line}");
        };
        let actual = temperature_differences(&series(primary), &series(comparison));
        assert_eq!(actual, series(expected), "{name}");
    }
}

#[test]
fn matches_reference_statistics() {
    let cases = include_str!("statistics.tsv");
    assert!(!cases.is_empty());
    for line in cases.lines() {
        let mut fields = line.split('\t');
        let name = fields.next().unwrap();
        let daily = series(fields.next().unwrap());
        let expected: Vec<_> = fields.collect();
        let result = analyze(&daily);
        if expected == ["NoValidData"] {
            assert_eq!(result, Err(NoValidData), "{name}");
            continue;
        }
        let s = result.expect(name);
        assert_eq!(expected.len(), 7, "{name}");
        assert!(
            (s.average_temperature - expected[0].parse::<f64>().unwrap()).abs() < 1e-10,
            "{name}"
        );
        assert_eq!(
            s.minimum_temperature,
            expected[1].parse::<f64>().unwrap(),
            "{name}"
        );
        assert_eq!(s.minimum_temperature_date, expected[2], "{name}");
        assert_eq!(
            s.maximum_temperature,
            expected[3].parse::<f64>().unwrap(),
            "{name}"
        );
        assert_eq!(s.maximum_temperature_date, expected[4], "{name}");
        assert_eq!(
            s.below_freezing_days,
            expected[5].parse::<usize>().unwrap(),
            "{name}"
        );
        assert_eq!(
            s.days_with_data,
            expected[6].parse::<usize>().unwrap(),
            "{name}"
        );
    }
}
