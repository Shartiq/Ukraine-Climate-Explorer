use super::*;
use std::collections::BTreeMap;
pub struct Trends {
    pub city: Option<Location>,
    pub years: [i32; 2],
    pub base: [i32; 2],
    pub metric: usize,
    pub season: usize,
    pub zoom: zoom::Timeline,
    report: Option<Report>,
    stats: Option<TrendStats>,
}

struct TrendStats {
    filters: (usize, usize, [i32; 2], [i32; 2]),
    city: Location,
    base: Series,
    all: Series,
    slopes: [Option<f64>; 4],
    coverage: (usize, usize),
}
include!("atlas_plots.rs");
fn year(y: i32, end: bool) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, if end { 12 } else { 1 }, if end { 31 } else { 1 }).unwrap()
}
impl Trends {
    pub fn new() -> Self {
        Self {
            city: None,
            years: [1996, 2025],
            base: [1991, 2020],
            metric: 0,
            season: 0,
            zoom: Default::default(),
            report: None,
            stats: None,
        }
    }
    pub fn set_report(&mut self, report: Report) {
        self.report = Some(report);
        self.stats = None;
    }

    // Reuse the daily aggregations while the chart pans, zooms or animates.
    fn prepare(&mut self) -> Option<(&Self, &TrendStats)> {
        let report = self.current()?;
        let filters = (self.metric, self.season, self.years, self.base);
        if self
            .stats
            .as_ref()
            .is_none_or(|stats| stats.filters != filters)
        {
            let s = report.cities[0].series(self.metric);
            let mut coverage = (0, 0);
            for (date, v) in s {
                if (self.years[0]..=self.years[1]).contains(&date.year()) {
                    coverage.0 += 1;
                    coverage.1 += usize::from(v.is_none());
                }
            }
            self.stats = Some(TrendStats {
                filters,
                city: report.query.primary,
                base: group(s, 3, self.season, self.base, false),
                all: group(s, 3, self.season, self.years, false),
                slopes: [1, 2, 3, 4]
                    .map(|i| fit(&group(s, 3, i, self.years, false)).map(|v| v.0 * 10.)),
                coverage,
            });
        }
        Some((self, self.stats.as_ref()?))
    }
    pub fn query(&self) -> Option<Query> {
        Some(Query {
            primary: self.city?,
            comparison: None,
            start: year(self.years[0].min(self.base[0]), false),
            end: year(self.years[1].max(self.base[1]), true),
        })
    }
    pub fn current(&self) -> Option<&Report> {
        let q = self.query()?;
        self.report.as_ref().filter(|r| {
            q.primary == r.query.primary && q.start >= r.query.start && q.end <= r.query.end
        })
    }
}
type Series = Vec<(i32, f64)>;
pub(super) fn group(
    points: &Points,
    agg: usize,
    season: usize,
    years: [i32; 2],
    total: bool,
) -> Series {
    let mut bins = BTreeMap::new();
    for &(d, v) in points {
        let Some(v) = v else { continue };
        let s = (d.month() % 12 / 3) as usize + 1;
        if d.year() < years[0] || d.year() > years[1] || season != 0 && s != season {
            continue;
        }
        let id = match agg {
            0 => d.num_days_from_ce(),
            1 => d.year() * 12 + d.month0() as i32,
            2 => d.year() * 4 + s as i32 - 1,
            _ => d.year(),
        };
        let (sum, count) = bins.entry(id).or_insert((0., 0));
        *sum += v;
        *count += 1;
    }
    bins.into_iter()
        .map(|(k, (v, n))| (k, if total { v } else { v / n as f64 }))
        .collect()
}
fn fit(s: &[(i32, f64)]) -> Option<(f64, f64)> {
    if s.len() < 2 {
        return None;
    }
    let x = s.iter().map(|a| a.0 as f64).sum::<f64>() / s.len() as f64;
    let y = s.iter().map(|a| a.1).sum::<f64>() / s.len() as f64;
    let m = s
        .iter()
        .map(|(a, b)| (*a as f64 - x) * (b - y))
        .sum::<f64>()
        / s.iter().map(|(a, _)| (*a as f64 - x).powi(2)).sum::<f64>();
    Some((m, y - m * x))
}
fn label(v: i32, agg: usize) -> String {
    match agg {
        0 => locale::short_date(NaiveDate::from_num_days_from_ce_opt(v).unwrap()),
        1 => locale::month(v as usize).into(),
        2 => tr(["Winter", "Spring", "Summer", "Autumn"][v as usize % 4]).into(),
        _ => v.to_string(),
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct PlotView {
    axis: zoom::Axis,
    pointer: Option<Pos2>,
    unit: &'static str,
}
enum Plot {
    Lines(PlotView),
    Bars(PlotView),
    Annual(f64, PlotView),
    Anomalies(PlotView),
}
fn analyze_view(
    ui: &mut Ui,
    c: &Canvas,
    area: Rect,
    series: &[Series],
    timeline: &mut zoom::Timeline,
    id: &'static str,
) -> PlotView {
    // Periods without observations still occupy space on the time axis.
    let lo = series.iter().filter_map(|s| s.first().map(|v| v.0)).min();
    let hi = series.iter().filter_map(|s| s.last().map(|v| v.0)).max();
    let count = lo.zip(hi).map_or(0, |(lo, hi)| hi - lo + 1);
    timeline.update(ui.ctx());
    let minimum = if count <= 1 {
        1.
    } else {
        2_f32.min(count as f32 - 0.5) / count as f32
    };
    let response = ui.interact(area, Id::new(id), Sense::click_and_drag());
    let pointer = timeline.interact(ui, &response, area, minimum);
    if count > 1 {
        let y = area.bottom() + 43.;
        let right = area.right();
        text(
            &c.p,
            area.left() - 38.,
            y,
            "Scroll to zoom   ·   Drag to pan",
            11.,
            tone().soft,
        );
        for (i, factor) in [1. / 1.5, 1.5].into_iter().enumerate() {
            let button = r(right - 167. + i as f32 * 30., y - 12., 24., 24.);
            if c.button(ui, button, Some(7 - i), "", Kind::Normal) {
                timeline.scale(ui.ctx(), factor, minimum, 0.5, false);
            }
        }
        if c.button(
            ui,
            r(right - 108., y - 12., 108., 24.),
            Some(12),
            "Reset zoom",
            Kind::Plain,
        ) {
            timeline.reset(ui.ctx());
        }
    }
    PlotView {
        axis: timeline.view,
        pointer,
        unit: "",
    }
}

fn plot(
    ui: &mut Ui,
    b: Rect,
    series: &[Series],
    agg: usize,
    mode: Plot,
    reveal: f32,
    names: &[String],
) {
    let p = ui.painter().clone();
    let mut it = series.iter().flatten();
    let Some(&(mut lo, mut min)) = it.next() else {
        center(&p, b.center(), "No data", 13., tone().soft);
        return;
    };
    let (mut hi, mut max) = (lo, min);
    for &(x, y) in it {
        lo = lo.min(x);
        hi = hi.max(x);
        min = min.min(y);
        max = max.max(y);
    }
    let bars = matches!(mode, Plot::Bars(_) | Plot::Anomalies(_));
    let view = match mode {
        Plot::Lines(v) | Plot::Bars(v) | Plot::Annual(_, v) | Plot::Anomalies(v) => v,
    };
    // Keep the freezing reference for temperature bars, including Kelvin.
    let origin = if matches!(mode, Plot::Bars(_)) && view.unit == units::current().label(0) {
        units::current().offset(0)
    } else {
        0.
    };
    if bars {
        min = min.min(origin);
        max = max.max(origin);
    }
    if let Plot::Annual(v, _) = mode {
        min = min.min(v);
        max = max.max(v)
    }
    let inches = units::current().rain == 1
        && [units::current().label(1), units::current().daily_label(1)].contains(&view.unit);
    let step_y = tick(((max - min) / 4.).max(if inches { 0.001 } else { 0.1 }));
    min = (min / step_y).floor() * step_y;
    max = (max / step_y).ceil() * step_y;
    if min == max {
        max += step_y;
    }
    let count = (hi - lo + 1) as f32;

    let left = view.axis.left * count;
    let step = b.width() / (view.axis.span * count);
    let x = |k: i32| b.left() + step * ((k - lo) as f32 + 0.5 - left);
    let y = |v: f64| b.bottom() - b.height() * ((v - min) / (max - min)) as f32;
    for i in 0..=((max - min) / step_y).round() as usize {
        let v = min + i as f64 * step_y;
        p.hline(
            b.x_range(),
            y(v),
            (
                1.,
                if (v - origin).abs() < 1e-7 {
                    white(83)
                } else {
                    tone().grid
                },
            ),
        );
        atlas::end(&p, b.left() - 10., y(v), ticks(v), 12., tone().mute);
    }
    // Keep tick positions tied to the calendar while dragging. Fade in finer
    // divisions as the space between labels grows, and clip to the plot edges.
    let first = (lo + left.floor() as i32).clamp(lo, hi);
    let last = (lo + (left + view.axis.span * count).ceil() as i32 - 1).clamp(first, hi);
    let trend = matches!(mode, Plot::Annual(..) | Plot::Anomalies(_));
    let (spacing_min, fade_width, margin) = if trend {
        (37., 17., 10.)
    } else {
        match agg {
            1 => (23., 5., 9.),
            2 => (47., 10., 21.),
            _ => (36., 10., 14.),
        }
    };
    // At high zoom a partly visible column may be the only cue to its month.
    // Let its label use the card's side padding when adjacent ticks are far apart.
    let margin = if trend {
        margin
    } else {
        (margin - (step - spacing_min - fade_width).max(0.)).max(-5.)
    };
    for k in first..=last {
        let spacing = step * (1 << k.trailing_zeros().min(20)) as f32;
        let edge = (x(k) - b.left()).min(b.right() - x(k));
        let alpha = ((spacing - spacing_min) / fade_width).clamp(0., 1.)
            * ((edge - margin) / 6.).clamp(0., 1.);
        let alpha = if trend && edge > 12. {
            let stride = (40. / step).ceil().max(1.) as i32;
            if k == hi || ((k - lo) % stride == 0 && (hi - k) as f32 * step >= 36.) {
                1.
            } else {
                0.
            }
        } else {
            alpha
        };
        if alpha > 0. {
            center(
                &p,
                pos2(x(k).clamp(b.left() + 7., b.right() - 7.), b.bottom() + 16.),
                label(k, agg),
                11.,
                tone().soft.gamma_multiply(alpha),
            );
        }
    }
    let hover = motion::popup(
        p.ctx(),
        Id::new(("plot-tip", b.top().to_bits(), lo, hi, agg, view.unit)),
        view.pointer.filter(|_| reveal >= 1.),
        0.13,
        0.12,
    );
    if matches!(mode, Plot::Annual(..)) && reveal >= 1. {
        let mut p = p.clone();
        p.multiply_opacity(1. - hover.map_or(0., |(_, alpha)| alpha));
        let s = &series[0];
        for (i, pt) in [
            s.iter().min_by(|a, b| a.1.total_cmp(&b.1)),
            s.iter().max_by(|a, b| a.1.total_cmp(&b.1)),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(&(k, v)) = pt
                && b.x_range().contains(x(k))
                && max > min
            {
                let px =
                    (x(k) + if i == 0 { 29. } else { 0. }).clamp(b.left() + 22., b.right() - 22.);
                let py =
                    (y(v) + if i == 0 { 3. } else { -18. }).clamp(b.top() + 8., b.bottom() - 8.);
                center(
                    &p,
                    pos2(px, py),
                    locale::number(if inches {
                        format!("{v:.3}")
                    } else {
                        format!("{v:.1}")
                    }),
                    12.,
                    tone().ink,
                );
            }
        }
    }
    let selected =
        hover.map(|(pt, _)| (lo + (left + (pt.x - b.left()) / step).floor() as i32).min(hi));
    let p = p.with_clip_rect(b);
    let mut overlay = p.clone();
    overlay.multiply_opacity(hover.map_or(0., |(_, alpha)| alpha));
    let mut details = Vec::new();
    if let Some(k) = selected {
        overlay.rect_filled(r(x(k) - step / 2., b.top(), step, b.height()), 0, white(13));
    }
    let mut clip = p.clip_rect();
    if !bars && reveal < 1. {
        clip.max.x = clip.right().min(b.left() - 6. + (b.width() + 12.) * reveal);
    }
    let p = p.with_clip_rect(clip);
    for (i, s) in series.iter().enumerate() {
        let smooth = matches!(mode, Plot::Lines(_)) && s.len() <= 60;
        // Include the adjoining points needed to interpolate both clipped edges.
        let start = s.partition_point(|v| v.0 < first).saturating_sub(2);
        let end = (s.partition_point(|v| v.0 <= last) + 2).min(s.len());
        let s = &s[start..end];
        if smooth {
            for run in s.chunk_by(|a, b| b.0 == a.0 + 1) {
                let pts = run
                    .iter()
                    .map(|&(k, v)| pos2(x(k), y(v)))
                    .collect::<Vec<_>>();
                if pts.len() == 1 {
                    p.circle_filled(pts[0], 2.5, colors()[i]);
                } else {
                    curve(&p, &pts, colors()[i]);
                }
            }
        }
        let mut prev = None;
        for &(k, v) in s {
            let a = pos2(x(k), y(v));
            let color = match mode {
                Plot::Annual(..) => tone().b,
                Plot::Anomalies(_) => {
                    if v < 0. {
                        tone().cold
                    } else {
                        tone().hot
                    }
                }
                _ => colors()[i],
            };
            if bars {
                let w =
                    (step * 0.7 / series.len() as f32).min(if matches!(mode, Plot::Anomalies(_)) {
                        46.
                    } else {
                        (14. / view.axis.span.sqrt()).min(42.)
                    });
                let width = w * 0.85;
                let center = a.x + w * (i as f32 - (series.len() - 1) as f32 * 0.5);
                let left = center - width * 0.5;
                let delay = 0.32 * ((a.x - b.left()) / b.width()).clamp(0., 1.);
                let progress = ((reveal - delay) / (1. - delay)).clamp(0., 1.);
                let top = y(origin) + (a.y - y(origin)) * progress;
                p.rect_filled(
                    Rect::from_two_pos(pos2(left, top), pos2(left + width, y(origin))),
                    2,
                    color,
                );
            } else {
                if let Some((old, pt)) = prev
                    && !smooth
                    && old == k - 1
                {
                    p.line_segment([pt, a], (2., color));
                }
                if matches!(mode, Plot::Annual(..)) || s.len() == 1 {
                    p.circle(a, 3.8, color, (1.4, tone().surface));
                }
                prev = Some((k, a));
            }
            if Some(k) == selected {
                details.push((color, v, i));
                if !bars {
                    overlay.circle(a, 5., tone().surface, (3., color));
                }
            }
        }
    }
    if let Plot::Annual(base, _) = mode {
        p.extend(Shape::dashed_line(
            &[pos2(b.left(), y(base)), pos2(b.right(), y(base))],
            (1., tone().mute),
            3.,
            4.,
        ));
        if let Some((m, q)) = fit(&series[0]) {
            // Start the dash pattern at the visible edge so panning does not make it flicker.
            let trend_point = |px: f32| {
                let year = lo as f64 + ((px - b.left()) / step + left - 0.5) as f64;
                pos2(px, y(m * year + q))
            };
            p.extend(Shape::dashed_line(
                &[
                    trend_point(x(lo).max(b.left())),
                    trend_point(x(hi).min(b.right())),
                ],
                (2., tone().a),
                7.,
                5.,
            ));
        }
    }
    if let Some(k) = selected {
        if let Plot::Annual(base, _) = mode
            && let Some((m, q)) = fit(&series[0])
            && !details.is_empty()
        {
            let anomaly = details[0].1 - base;
            details.push((tone().a, k as f64 * m + q, 1));
            details.push((tone().mute, anomaly, 2));
        }
        if details.is_empty() {
            return;
        }
        let p = overlay;
        let anchor = hover.unwrap().0.x;
        let width = if view.unit.is_empty() { 174. } else { 244. };
        let left = if anchor + width + 16. > b.right() {
            anchor - width - 16.
        } else {
            anchor + 16.
        }
        .clamp(b.left(), b.right() - width);
        let top = b.top() + 15.;
        let panel = r(left, top, width, 35. + details.len() as f32 * 22.);
        p.rect(panel, 9, tone().paper, (1., white(45)), StrokeKind::Inside);
        let period = match agg {
            0 => locale::date(NaiveDate::from_num_days_from_ce_opt(k).unwrap()),
            1 => format!("{} {}", label(k, agg), k / 12),
            2 => format!("{} {}", label(k, agg), k / 4),
            _ => label(k, agg),
        };
        text(&p, left + 12., top + 16., period, 12., tone().ink);
        atlas::end(
            &p,
            left + width - 13.,
            top + 16.,
            view.unit,
            12.,
            tone().mute,
        );
        for (j, (color, v, idx)) in details.into_iter().enumerate() {
            let y = top + 39. + j as f32 * 22.;
            dot(&p, left + 15., y, color);
            if matches!(mode, Plot::Annual(..)) {
                text(
                    &p,
                    left + 26.,
                    y,
                    ["Mean", "Trend", "Anomaly"][j],
                    11.,
                    tone().mute,
                );
            } else if let Some(name) = names.get(idx) {
                text(&p, left + 26., y, name, 11., tone().mute);
            } else {
                text(&p, left + 26., y, "Anomaly", 11., tone().mute);
            }
            right(
                &p,
                left + width - 13.,
                y,
                locale::number(if inches {
                    format!("{v:.3}")
                } else {
                    format!("{v:.2}")
                }),
                tone().ink,
            );
        }
    }
}
fn fmt(v: Option<f64>, unit: &str) -> String {
    v.map_or("—".into(), |a| {
        format!("{} {}", locale::number(format!("{a:.1}")), tr(unit))
    })
}
pub(super) fn metrics(city: &data::CityData) -> [Option<f64>; 7] {
    let rain = city.series(1);
    let avg = mean(rain);
    [
        avg.map(|_| rain.iter().filter_map(|x| x.1).sum()),
        avg.map(|_| rain.iter().filter(|x| x.1.is_some_and(|v| v >= 1.)).count() as f64),
        mean(city.series(2)),
        mean(city.series(3)),
        city.stats.as_ref().map(|_| {
            city.daily
                .iter()
                .filter(|x| x.1.is_some_and(|v| v > 30.))
                .count() as f64
        }),
        city.stats.as_ref().map(|s| s.freezing as f64),
        mean(city.series(4)),
    ]
}
fn empty_chart(c: &Canvas, b: Rect, empty: bool, trend: bool, busy: bool) {
    let p = &c.p;
    let mid = b.center();
    let (title, hint) = if busy {
        ("Loading climate data…", "NASA POWER")
    } else if empty {
        (
            "Select a location",
            "Search for a city or address, or pick a point in Explore",
        )
    } else if trend {
        (
            "Ready to analyze",
            "Press Analyze Trends to view annual changes",
        )
    } else {
        ("Ready to analyze", "Press Load Data to view this period")
    };
    let icon = mid - vec2(0., 42.);
    p.circle(
        icon,
        29.,
        tone().a.gamma_multiply(0.09),
        (1., tone().a.gamma_multiply(0.36)),
    );
    c.icon(
        if empty {
            10
        } else if trend {
            2
        } else {
            23
        },
        icon,
        26.,
        tone().a,
    );
    center(p, mid + vec2(0., 16.), title, 18., tone().ink);
    center(p, mid + vec2(0., 47.), hint, 13., tone().mute);
}
impl State {
    pub fn metrics(&mut self, ui: &mut Ui, c: &Canvas, fx: &mut Motion<'_>) {
        card(&c.p, r(161., 368., 336., 202.));
        cap(&c.p, 174., 389., "Metrics");
        for (i, (x, y, w)) in [
            (174., 409., 122.),
            (304., 409., 132.),
            (174., 449., 78.),
            (260., 449., 128.),
        ]
        .into_iter()
        .enumerate()
        {
            fx.item(45. + i as f32 * 38.);
            if c.button(
                ui,
                r(x, y, w, 32.),
                Some(14 + i),
                METRICS[i],
                if self.metric == i {
                    Kind::Active
                } else {
                    Kind::Normal
                },
            ) {
                self.metric = i;
            }
        }
        fx.item(200.);
        text(&c.p, 174., 502., "Aggregation", 13., tone().mute);
        segments(
            ui,
            r(174., 517., 310., 40.),
            &["Day", "Month", "Season", "Year"],
            &mut self.aggregation,
        );
    }
    pub fn analyze(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let (dx, dy) = extra(ui);
        let previous = (self.metric, self.aggregation);
        self.setup(ui, c, 149., 32., true);
        if previous != (self.metric, self.aggregation) {
            self.analyze_zoom[0] = Default::default();
        }
        let mut zoom = self.analyze_zoom;
        let mut fx = Motion::new(self, p);
        fx.panel(0., vec2(0., 6.));
        c.glass(r(533., 32., 875. + dx, 836. + dy));
        fx.panel(25., vec2(0., -10.));
        let titles = [
            "Avg temperature",
            "Precipitation",
            "Wind speed",
            "Solar energy",
        ];
        let Some(report) = self.current() else {
            text(p, 555., 65., "Climate overview", 20., tone().ink);
            for (i, title) in titles.iter().enumerate() {
                fx.result(67. + i as f32 * 33., vec2(0., 13.));
                let x = 546. + i as f32 * (215.25 + dx * 0.25);
                card(p, r(x, 111., 203.25 + dx * 0.25, 110.));
                fx.item(65.);
                c.icon(14 + i, pos2(x + 20., 137.), 16., tone().ink);
                text(p, x + 33., 137., title, 12., tone().mute);
                fx.item(125.);
                text(p, x + 17., 181., "—", 19., tone().soft);
            }
            fx.result(170., vec2(0., 12.));
            let b = r(546., 233., 849. + dx, 620. + dy);
            card(p, b);
            empty_chart(
                c,
                b,
                self.query.primary.is_none(),
                false,
                self.pending.is_some(),
            );
            return;
        };
        let export = c.button(
            ui,
            r(1221. + dx, 56., 118., 32.),
            Some(19),
            "Export CSV",
            Kind::Normal,
        );
        let save = c.button(ui, r(1351. + dx, 52., 40., 40.), Some(3), "", Kind::Normal);
        fx.result(25., vec2(0., -10.));
        let mut x = 559.;
        for (i, &color) in colors().iter().take(report.cities.len()).enumerate() {
            if i == 1 {
                text(p, x, 63., "vs", 20., tone().soft);
                x += 36.;
            }
            dot(p, x, 63., color);
            x = p
                .text(
                    pos2(x + 11., 63.),
                    Align2::LEFT_CENTER,
                    {
                        let place = if i == 0 {
                            report.query.primary
                        } else {
                            self.query.comparison.unwrap()
                        };
                        address::fit(p, &self.addresses.name(place), 16., 275. + dx * 0.5)
                    },
                    font(
                        if report.query.primary.custom()
                            || self.query.comparison.is_some_and(Location::custom)
                        {
                            16.
                        } else {
                            20.
                        },
                    ),
                    tone().ink,
                )
                .right()
                + 11.;
        }
        mono(
            p,
            554.,
            88.,
            format!(
                "{} – {}  ·  {} days  ·  daily observations",
                self.query.start.format("%d.%m.%Y"),
                self.query.end.format("%d.%m.%Y"),
                report.cities[0].daily.len()
            ),
            tone().soft,
        );
        let short = |i| {
            let loc = if i == 0 {
                report.query.primary
            } else {
                self.query.comparison.unwrap()
            };
            address::fit(p, data::short_name(&self.addresses.label(loc)), 11., 73.)
        };
        let values: Vec<_> = report.cities.iter().map(metrics).collect();
        for (i, title) in titles.iter().enumerate() {
            fx.result(67. + i as f32 * 33., vec2(0., 13.));
            let x = 546. + i as f32 * (215.25 + dx * 0.25);
            card(p, r(x, 111., 203.25 + dx * 0.25, 110.));
            fx.item(45.);
            c.icon(14 + i, pos2(x + 20., 137.), 16., tone().ink);
            text(p, x + 33., 137., title, 12., tone().mute);
            let mut first = None;
            for (j, city) in report.cities.iter().enumerate() {
                fx.item(96. + j as f32 * 58.);
                let y = 167. + j as f32 * 27.;
                dot(p, x + 21., y, colors()[j]);
                let v = if i == 0 {
                    city.stats.as_ref().map(|s| s.avg)
                } else {
                    values[j][[0, 0, 2, 3][i]]
                };
                text(
                    p,
                    x + 30.,
                    y,
                    fmt(v, ["°C", "mm", "m/s", "kWh/m²"][i]),
                    16.,
                    tone().ink,
                );
                right(p, x + 190. + dx * 0.25, y, short(j), tone().soft);
                if let (Some(a), Some(b)) = (first, v) {
                    let d: f64 = b - a;
                    p.rect_filled(r(x + 136. + dx * 0.25, 128., 60., 18.), 4, white(14));
                    right(
                        p,
                        x + 192. + dx * 0.25,
                        137.,
                        format!("Δ{d:+.1}"),
                        tone().mute,
                    );
                }
                first = v;
            }
        }
        let delays = [148., 204., 247.];
        for ((b, s), delay) in [
            (
                r(546., 233., 849. + dx, 330. + dy),
                format!(
                    "{} average {}, {}",
                    ["Daily", "Monthly", "Seasonal", "Yearly"][self.aggregation],
                    METRICS[self.metric],
                    UNITS[self.metric]
                ),
            ),
            (
                r(546., 575. + dy, 418.5 + dx * 0.5, 280.),
                "Precipitation by month, mm".into(),
            ),
            (
                r(976.5 + dx * 0.5, 575. + dy, 418.5 + dx * 0.5, 280.),
                "More metrics".into(),
            ),
        ]
        .into_iter()
        .zip(delays)
        {
            fx.result(delay, vec2(0., 16.));
            card(p, b);
            fx.item(60.);
            cap(p, b.left() + 17., b.top() + 25., &s);
            let mut end = b.right() - 17.;
            for i in (0..report.cities.len()).rev() {
                end = p
                    .text(
                        pos2(end, b.top() + 25.),
                        Align2::RIGHT_CENTER,
                        short(i),
                        font(11.),
                        tone().mute,
                    )
                    .left()
                    - 10.;
                dot(p, end, b.top() + 25., colors()[i]);
                end -= 15.;
            }
        }
        let series = |metric, agg, total| {
            report
                .cities
                .iter()
                .map(|c| group(c.series(metric), agg, 0, [0, 9999], total))
                .collect::<Vec<_>>()
        };
        let names = (0..report.cities.len()).map(short).collect::<Vec<_>>();
        fx.result(delays[0], vec2(0., 16.));
        let main = r(603., 286., 771. + dx, 215. + dy);
        let lines = series(self.metric, self.aggregation, false);
        let view = analyze_view(ui, c, main, &lines, &mut zoom[0], "analyze-lines");
        plot(
            ui,
            main,
            &lines,
            self.aggregation,
            Plot::Lines(view),
            fx.series(190., "analyze-series", (self.metric, self.aggregation)),
            &names,
        );
        fx.result(delays[1], vec2(0., 16.));
        let rain = r(601., 626. + dy, 346. + dx * 0.5, 166.);
        let bars = series(1, 1, true);
        let view = analyze_view(ui, c, rain, &bars, &mut zoom[1], "analyze-rain");
        plot(ui, rain, &bars, 1, Plot::Bars(view), fx.trace(245.), &names);
        fx.result(delays[2], vec2(0., 16.));
        for (i, (label, unit)) in [
            ("Total precipitation", "mm"),
            ("Rainy days ≥ 1 mm", ""),
            ("Avg wind speed", "m/s"),
            ("Solar energy / day", "kWh/m²"),
            ("Hot days > 30 °C", ""),
            ("Freezing days", ""),
            ("Avg humidity", "%"),
        ]
        .iter()
        .enumerate()
        {
            fx.item(48. + i as f32 * 34.);
            let y = 632. + dy + 31. * i as f32;
            text(p, 994. + dx * 0.5, y, label, 13., tone().mute);
            line(p, 994. + dx * 0.5, y + 15., 383. + dx * 0.5);
            for (j, v) in values.iter().enumerate() {
                right(
                    p,
                    1276. + dx + 101. * j as f32,
                    y,
                    fmt(v[i], unit),
                    tone().ink,
                );
            }
        }
        self.analyze_zoom = zoom;
        if export {
            self.export_requested = true;
        }
        if save {
            self.save(false)
        }
    }
    pub fn trends(&mut self, ui: &mut Ui, c: &Canvas) {
        let p = &c.p;
        let (dx, dy) = extra(ui);
        let mut fx = Motion::new(self, p);
        fx.panel(0., vec2(0., -12.));
        let t = &mut self.trends;
        c.glass(r(149., 32., 1259. + dx, 150.));
        for (i, (label, value, icon, menu)) in [
            (
                "Location",
                t.city
                    .map_or("Select location".into(), |loc| self.addresses.name(loc)),
                10,
                Menu::TrendCity,
            ),
            (
                "Climate metric",
                METRICS[t.metric].into(),
                14 + t.metric,
                Menu::Metric,
            ),
            (
                "Analysis period",
                format!("{} – {}", t.years[0], t.years[1]),
                13,
                Menu::Years,
            ),
            (
                "Baseline period",
                format!("{} – {}", t.base[0], t.base[1]),
                13,
                Menu::Baseline,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            fx.item(45. + i as f32 * 37.);
            let x = 166. + (266.5 + dx * 0.25) * i as f32;
            text(p, x, 58., label, 13., tone().mute);
            if self
                .picker
                .field(ui, c, r(x, 73., 254.5 + dx * 0.25, 40.), menu, icon, &value)
            {
                self.menu = Some(menu)
            }
        }
        fx.item(184.);
        let action = r(1232. + dx, 73., 159., 40.);
        let select = self.pending.is_none() && t.city.is_none();
        if select {
            self.picker.anchor(Menu::TrendCity, Source::Select, action);
        }
        let run = c.button(
            ui,
            action,
            Some(if t.city.is_none() { 10 } else { 2 }),
            if self.pending.is_some() {
                "Loading…"
            } else if t.city.is_none() {
                "Select location"
            } else {
                "Analyze Trends"
            },
            Kind::Gold,
        );
        fx.item(143.);
        let mut index = [10, 20, 30]
            .iter()
            .position(|&n| t.years[1] - t.years[0] + 1 == n)
            .unwrap_or(3);
        let range = r(166., 125., 600.5 + dx * 0.5, 40.);
        self.picker
            .anchor(Menu::Years, Source::Custom, segment_rect(range, 4, 3));
        let changed = segments(
            ui,
            range,
            &["10 Years", "20 Years", "30 Years", "Custom"],
            &mut index,
        );
        if changed {
            if index == 3 {
                self.picker.origin = Some(Source::Custom);
                self.menu = Some(Menu::Years)
            } else {
                t.years[0] = (t.years[1] - [9, 19, 29][index]).max(1981);
                t.zoom = Default::default();
            }
        }
        fx.item(198.);
        segments(
            ui,
            r(790.5 + dx * 0.5, 125., 600.5 + dx * 0.5, 40.),
            &["Annual", "Winter", "Spring", "Summer", "Autumn"],
            &mut t.season,
        );
        fx.panel(52., vec2(-10., 5.));
        c.glass(r(149., 198., 935. + dx, 670. + dy));
        fx.panel(76., vec2(12., 0.));
        c.glass(r(1100. + dx, 198., 308., 670. + dy));
        fx.refresh("trends-filters", (t.metric, t.season, t.years, t.base));
        fx.result(87., vec2(0., 10.));
        if run {
            if select {
                self.open_at(Menu::TrendCity, Source::Select);
            } else {
                self.load(ui.ctx(), true);
            }
        }
        let t = &mut self.trends;
        let Some((t, stats)) = t.prepare() else {
            let b = r(149., 198., 935. + dx, 670. + dy);
            text(p, 166., 230., "Climate trends", 20., tone().ink);
            empty_chart(c, b, t.city.is_none(), true, self.pending.is_some());
            for (i, name) in [
                "Trend per decade",
                "Average",
                "Highest",
                "Lowest",
                "Data completeness",
            ]
            .iter()
            .enumerate()
            {
                fx.result(110. + i as f32 * 37., vec2(10., 4.));
                let y = 211. + i as f32 * 130.;
                card(p, r(1113. + dx, y, 282., 118.));
                fx.item(58.);
                cap(p, 1130. + dx, y + 29., name);
                fx.item(120.);
                text(p, 1130. + dx, y + 74., "—", 20., tone().soft);
            }
            return;
        };
        let mut zoom = t.zoom;
        let city = stats.city;
        let unit = UNITS[t.metric];
        let base = &stats.base;
        let all = &stats.all;
        let avg = |s: &[(i32, f64)]| s.iter().map(|v| v.1).sum::<f64>() / s.len() as f64;
        if base.is_empty() || all.is_empty() {
            center(
                p,
                pos2(620., 530.),
                "No data for this period",
                16.,
                tone().mute,
            );
            return;
        }
        let baseline = avg(base);
        text(
            p,
            166.,
            230.,
            format!(
                "{}  climate trends",
                address::fit(p, &self.addresses.name(city), 20., 515. + dx)
            ),
            20.,
            tone().ink,
        );
        mono(
            p,
            166.,
            255.,
            format!(
                "{:.2}° N, {:.2}° E  ·  {}–{}  ·  NASA POWER",
                city.info().1,
                city.info().2,
                t.years[0],
                t.years[1]
            ),
            tone().soft,
        );
        fx.item(58.);
        let export = c.button(
            ui,
            r(848. + dx, 222., 89., 32.),
            Some(19),
            "Export",
            Kind::Normal,
        );
        let save = c.button(
            ui,
            r(949. + dx, 222., 118., 32.),
            Some(3),
            "Save Study",
            Kind::Normal,
        );
        cap(
            p,
            166.,
            290.,
            &format!("Annual {} trend, {unit}", METRICS[t.metric]),
        );
        text(p, 534. + dx, 290., "— Mean", 12., tone().b);
        text(p, 600. + dx, 290., "-- Trend", 12., tone().a);
        text(
            p,
            666. + dx,
            290.,
            format!("··· Baseline {baseline:.1}"),
            12.,
            tone().mute,
        );
        fx.item(108.);
        let main = r(202., 324., 855. + dx, 305. + dy);
        let anomalies = r(202., 706. + dy, 855. + dx, 123.);
        let years = (all.last().unwrap().0 - all[0].0 + 1) as f32;
        let minimum = (3. / years).min(1.);
        zoom.update(ui.ctx());
        for (i, factor) in [1. / 1.5, 1.5].into_iter().enumerate() {
            if c.button(
                ui,
                r(824. + dx + i as f32 * 36., 274., 32., 32.),
                Some(7 - i),
                "",
                Kind::Normal,
            ) {
                zoom.scale(ui.ctx(), factor, minimum, 0.5, false);
            }
        }
        if c.button(
            ui,
            r(906. + dx, 274., 132., 32.),
            Some(12),
            "Reset zoom",
            Kind::Plain,
        ) {
            zoom.reset(ui.ctx());
        }
        let [main_pointer, anomaly_pointer] = [main, anomalies].map(|area| {
            let response = ui.interact(
                area,
                Id::new(("trend-axis", area == main)),
                Sense::click_and_drag(),
            );
            zoom.interact(ui, &response, area, minimum)
        });
        let axis = zoom.view;
        fx.item(135.);
        let delta = all.iter().map(|(k, v)| (*k, v - baseline)).collect();
        plot(
            ui,
            main,
            std::slice::from_ref(all),
            3,
            Plot::Annual(
                baseline,
                PlotView {
                    axis,
                    pointer: main_pointer,
                    unit: "",
                },
            ),
            fx.trend(172.),
            &[],
        );
        fx.result(179., vec2(0., 14.));
        cap(
            p,
            166.,
            675. + dy,
            &format!("{} anomalies, {unit}", METRICS[t.metric]),
        );
        right(
            p,
            1067. + dx,
            675. + dy,
            format!("vs {}–{} mean", t.base[0], t.base[1]),
            tone().mute,
        );
        center(
            p,
            pos2(main.center().x, 675. + dy),
            "Scroll to zoom   ·   Drag to pan   ·   Double-click to reset",
            11.,
            tone().soft,
        );
        fx.item(115.);
        plot(
            ui,
            anomalies,
            &[delta],
            3,
            Plot::Anomalies(PlotView {
                axis,
                pointer: anomaly_pointer,
                unit: "",
            }),
            fx.trend(311.),
            &[],
        );
        for (i, (y, h)) in [
            (211., 142.),
            (365., 111.),
            (488., 186.),
            (686., 80. + dy),
            (778. + dy, 74.),
        ]
        .into_iter()
        .enumerate()
        {
            fx.result(105. + i as f32 * 38., vec2(12., 4.));
            card(p, r(1113. + dx, y, 282., h));
        }
        fx.result(105., vec2(12., 4.));
        cap(p, 1130. + dx, 239., &format!("{} trend", METRICS[t.metric]));
        let slope = fit(all).map(|v| v.0 * 10.);
        let mut quality = String::new();
        if let Some((m, b)) = fit(all) {
            let mean = avg(all);
            let total = all.iter().map(|v| (v.1 - mean).powi(2)).sum::<f64>();
            let residual = all
                .iter()
                .map(|v| (v.1 - m * v.0 as f64 - b).powi(2))
                .sum::<f64>();
            if total > 0. {
                quality = format!("R² {:.2}  ·  ", 1. - residual / total);
            }
            let (label, color) = if m > 0. {
                ("Rising", success())
            } else if m < 0. {
                ("Falling", tone().cold)
            } else {
                ("Stable", tone().mute)
            };
            p.rect_filled(
                r(1303. + dx, 228., 75., 22.),
                11,
                color.gamma_multiply(0.13),
            );
            dot(p, 1315. + dx, 239., color);
            center(p, pos2(1346. + dx, 239.), label, 11., color);
        }
        fx.item(108.);
        text(
            p,
            1130. + dx,
            286.,
            slope.map_or("—".into(), |v| format!("{v:+.2}")),
            40.,
            tone().ink,
        );
        right(p, 1377. + dx, 303., format!("{unit} / decade"), tone().mute);
        mono(
            p,
            1130. + dx,
            328.,
            format!("{quality}{} years  ·  linear fit", all.len()),
            tone().soft,
        );
        fx.result(143., vec2(12., 4.));
        let high = all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let low = all.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        for (i, (name, d, v)) in [
            ("Average", String::new(), avg(all)),
            ("Highest", high.0.to_string(), high.1),
            ("Lowest", low.0.to_string(), low.1),
        ]
        .into_iter()
        .enumerate()
        {
            fx.item(50. + i as f32 * 50.);
            let y = 389. + 31. * i as f32;
            text(p, 1130. + dx, y, name, 13., tone().mute);
            mono(p, 1220. + dx, y, d, tone().ink);
            right(p, 1377. + dx, y, fmt(Some(v), unit), tone().ink);
            line(p, 1130. + dx, y + 15., 248.);
        }
        fx.result(181., vec2(12., 4.));
        cap(p, 1130. + dx, 513., "Seasonal trends / decade");
        let slopes = stats.slopes;
        let max = slopes
            .iter()
            .flatten()
            .map(|v| v.abs())
            .fold(0.001, f64::max);
        for (i, l) in ["Winter", "Spring", "Summer", "Autumn"].iter().enumerate() {
            fx.item(65. + i as f32 * 50.);
            let y = 538. + 34. * i as f32;
            text(p, 1130. + dx, y, l, 13., tone().mute);
            if let Some(v) = slopes[i] {
                p.rect_filled(
                    r(
                        1198. + dx,
                        y - 3.,
                        115. * (v.abs() / max) as f32 * fx.trace(190. + i as f32 * 30.),
                        6.,
                    ),
                    3,
                    if v >= 0. { tone().a } else { tone().b },
                );
                right(p, 1377. + dx, y, format!("{v:+.2}"), tone().ink);
            }
        }
        fx.result(219., vec2(12., 4.));
        cap(p, 1130. + dx, 706. + dy, "Period averages");
        let chunk = all.len().div_ceil(3);
        for (i, part) in all.chunks(chunk).enumerate() {
            fx.item(60. + i as f32 * 55.);
            let x = 1130. + dx + 85. * i as f32;
            mono(p, x, 729. + dy, format!("{:.1}", avg(part)), tone().ink);
            text(
                p,
                x,
                745. + dy,
                format!("{}–{}", part[0].0, part.last().unwrap().0),
                11.,
                tone().soft,
            );
        }
        fx.result(257., vec2(12., 4.));
        let (n, miss) = stats.coverage;
        text(
            p,
            1130. + dx,
            804. + dy,
            "Data completeness",
            13.,
            tone().mute,
        );
        right(
            p,
            1377. + dx,
            804. + dy,
            format!("{:.1}%", 100. * (n - miss) as f64 / n as f64),
            tone().ink,
        );
        mono(
            p,
            1130. + dx,
            828. + dy,
            format!("{miss} of {n} days missing"),
            tone().soft,
        );
        self.trends.zoom = zoom;
        if export {
            self.export_requested = true;
        }
        if save {
            self.save(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trend_cache_tracks_filters_and_replaced_reports() {
        let mut t = Trends::new();
        let report = data::archived_trend();
        t.city = Some(report.query.primary);
        t.set_report(report);
        for (metric, season, years, base) in [
            (0, 0, [1996, 2025], [1991, 2020]),
            (0, 1, [1996, 2025], [1991, 2020]),
            (0, 1, [2000, 2020], [1995, 2015]),
            (2, 1, [2000, 2020], [1995, 2015]),
        ] {
            t.metric = metric;
            t.season = season;
            t.years = years;
            t.base = base;
            let (current, stats) = t.prepare().unwrap();
            let points = current.current().unwrap().cities[0].series(metric);
            assert_eq!(stats.all, group(points, 3, season, years, false));
            assert_eq!(stats.base, group(points, 3, season, base, false));
            assert_eq!(
                stats.coverage.0,
                points
                    .iter()
                    .filter(|(d, _)| (years[0]..=years[1]).contains(&d.year()))
                    .count()
            );
        }
        let mut replacement = data::archived_trend();
        replacement.cities[0].extra[1].clear();
        t.set_report(replacement);
        assert!(t.prepare().unwrap().1.all.is_empty());
        t.city = None;
        assert!(t.prepare().is_none());
    }
    #[test]
    fn annual_series_and_regression() {
        let points = vec![
            (year(2000, false), Some(1.)),
            (year(2000, true), Some(3.)),
            (year(2001, false), None),
            (year(2002, false), Some(3.)),
        ];
        let s = group(&points, 3, 0, [2000, 2002], false);
        assert_eq!(s, vec![(2000, 2.), (2002, 3.)]);
        assert_eq!(fit(&s).unwrap().0, 0.5);
        assert!(fit(&s[..1]).is_none());
    }
}
