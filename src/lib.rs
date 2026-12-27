//! Daily climate statistics independent of networking and the desktop UI.

use chrono::{Datelike, Days, NaiveDate};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Week,
    Month,
}

pub fn period_averages(
    daily: &[(&str, Option<f64>)],
    period: Period,
) -> Result<Vec<(NaiveDate, Option<f64>)>, chrono::ParseError> {
    let mut buckets = Vec::new();
    let mut positions = HashMap::new();
    for &(key, reading) in daily {
        let date = NaiveDate::parse_from_str(key, "%Y%m%d")?;
        let start = match period {
            Period::Week => date - Days::new(date.weekday().num_days_from_monday().into()),
            Period::Month => date.with_day(1).unwrap(),
        };
        let index = *positions.entry(start).or_insert_with(|| {
            buckets.push((start, 0.0, 0usize));
            buckets.len() - 1
        });
        if let Some(value) = reading {
            buckets[index].1 += value;
            buckets[index].2 += 1;
        }
    }
    Ok(buckets
        .into_iter()
        .map(|(date, sum, count)| (date, (count > 0).then(|| sum / count as f64)))
        .collect())
}

/// Compute comparison minus primary for daily series with unique dates.
/// Keep primary order, then append comparison-only dates in their source order.
/// Missing dates and missing readings both yield None.
pub fn temperature_differences<D: Copy + Eq + std::hash::Hash>(
    primary: &[(D, Option<f64>)],
    comparison: &[(D, Option<f64>)],
) -> Vec<(D, Option<f64>)> {
    let mut remaining: HashMap<_, _> = comparison.iter().copied().collect();
    let mut differences = Vec::with_capacity(primary.len().max(comparison.len()));
    for &(date, first) in primary {
        let second = remaining.remove(&date).flatten();
        differences.push((date, second.zip(first).map(|(b, a)| b - a)));
    }
    for &(date, _) in comparison {
        if remaining.contains_key(&date) {
            differences.push((date, None));
        }
    }
    differences
}

#[derive(Debug, PartialEq)]
pub struct Statistics<'a> {
    pub average_temperature: f64,
    pub minimum_temperature: f64,
    pub minimum_temperature_date: &'a str,
    pub maximum_temperature: f64,
    pub maximum_temperature_date: &'a str,
    pub below_freezing_days: usize,
    pub days_with_data: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NoValidData;

/// Pass unique yyyyMMdd dates in source order and finite Celsius readings.
/// The NASA adapter must convert missing readings (-999) to None.
/// Ties retain the first observation, as in ClimateAnalyzer.Analyze.
pub fn analyze<'a>(daily: &[(&'a str, Option<f64>)]) -> Result<Statistics<'a>, NoValidData> {
    let mut valid = daily
        .iter()
        .filter_map(|&(date, value)| value.map(|v| (date, v)));
    let (date, first) = valid.next().ok_or(NoValidData)?;
    let mut sum = first;
    let mut min = (date, first);
    let mut max = (date, first);
    let mut freezing = usize::from(first < 0.0);
    let mut count = 1;
    for (date, value) in valid {
        sum += value;
        count += 1;
        freezing += usize::from(value < 0.0);
        if value < min.1 {
            min = (date, value);
        }
        if value > max.1 {
            max = (date, value);
        }
    }
    Ok(Statistics {
        average_temperature: sum / count as f64,
        minimum_temperature: min.1,
        minimum_temperature_date: min.0,
        maximum_temperature: max.1,
        maximum_temperature_date: max.0,
        below_freezing_days: freezing,
        days_with_data: count,
    })
}
