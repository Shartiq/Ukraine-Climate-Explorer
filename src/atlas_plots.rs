use crate::atlas::{SIDE, end, summary};

fn display_difference(diff: f64, precision: usize) -> String {
    if diff == 0. {
        return "0".into();
    }
    if diff.abs() < 0.005 {
        return if diff.is_sign_positive() {
            "< +0.01"
        } else {
            "> −0.01"
        }
        .into();
    }
    format!("{diff:+.precision$}")
}
fn tick(raw: f64) -> f64 {
    let s = 10f64.powf(raw.max(1e-6).log10().floor());
    [1., 2., 2.5, 5., 10.]
        .into_iter()
        .find(|v| s * v >= raw)
        .unwrap_or(10.)
        * s
}
fn ticks(v: f64) -> String {
    if v.abs() < 1e-8 {
        "0".into()
    } else {
        locale::number(
            format!("{v:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned(),
        )
    }
}
const BASE_HINT: &str = "The baseline is the average for the selected reference period. Anomalies are measured relative to it.";
pub(super) fn monthly_plot(
    ui: &mut Ui,
    c: &Canvas,
    timeline: &mut zoom::Timeline,
    area: Rect,
    data: &Series,
    reveal: f32,
) {
    let Some((first, last)) = data.first().zip(data.last()) else {
        return;
    };
    let months = last.0 - first.0;
    let view = if months > 2 {
        navigation(
            ui,
            c,
            timeline,
            "explore-monthly",
            area,
            months,
            area.top() - 43.,
        )
    } else {
        PlotView {
            pointer: ui
                .interact(area.expand(6.), Id::new("short-monthly"), Sense::hover())
                .hover_pos(),
            ..Default::default()
        }
    };
    sparkline(&c.p, view, area, data, reveal);
}

// Anchor ticks to calendar boundaries so they stay on the same dates while panning.
fn month_ticks(p: &Painter, b: Rect, first: i32, n: i32, axis: zoom::Axis, x: impl Fn(i32) -> f32) {
    let span = n as f32 * axis.span;
    let start = first + (axis.left * n as f32 - 0.0001).ceil() as i32;
    let end = first + ((axis.left + axis.span) * n as f32 + 0.0001).floor() as i32;
    let years = span >= 24.;
    let caption = |key: i32| {
        if years {
            (key / 12).to_string()
        } else if start / 12 == end / 12 {
            label(key, 1)
        } else {
            format!("{} ’{:02}", label(key, 1), key / 12 % 100)
        }
    };
    let width = (start..=end.min(start + 11))
        .map(|key| {
            p.layout_no_wrap(caption(key), font(11.), tone().mute)
                .size()
                .x
        })
        .fold(0., f32::max);
    let needed = (width + 10.) * span / b.width();
    let step = [1, 2, 3, 6, 12, 24, 36, 60, 120, 240, 600, 1200]
        .into_iter()
        .find(|&s| s as f32 >= needed && (!years || s >= 12))
        .unwrap_or(1200);
    let mut right = f32::NEG_INFINITY;
    for key in (start..=end).filter(|k| k % step == 0 || n == 0) {
        let text = p.layout_no_wrap(caption(key), font(11.), tone().mute);
        let left =
            (x(key) - text.size().x * 0.5).clamp(b.left() - 14., b.right() + 14. - text.size().x);
        if left >= right + 8. {
            right = left + text.size().x;
            p.galley(
                pos2(left, b.bottom() + 20. - text.size().y * 0.5),
                text,
                tone().mute,
            );
        }
    }
}

pub(super) fn sparkline(p: &Painter, view: PlotView, b: Rect, series: &Series, reveal: f32) {
    let Some(&(first, _)) = series.first() else {
        return;
    };
    let n = series.last().unwrap().0 - first;
    let u = units::current();
    let freezing = u.offset(0);
    let lo = series.iter().fold(freezing, |a, v| a.min(v.1));
    let hi = series.iter().fold(freezing, |a, v| a.max(v.1));
    let step = tick(((hi - lo) / 5.).max(1.));
    let min = (lo / step).floor() * step;
    let max = ((hi / step).ceil() * step).max(min + step);
    let y = |v: f64| b.bottom() - b.height() * ((v - min) / (max - min)) as f32;
    for i in 0..=((max - min) / step).round() as usize {
        let v = min + i as f64 * step;
        let yy = y(v);
        end(p, b.left() - 10., yy, ticks(v), 11., tone().mute);
        p.hline(
            b.x_range(),
            yy,
            (
                1.,
                if (v - freezing).abs() < 1e-7 {
                    white(75)
                } else {
                    tone().grid
                },
            ),
        );
    }
    let mut hover = None;
    let mut nearest = 13.0;
    let mut prev: Option<(i32, Pos2)> = None;
    let front = b.left() - 5. + (b.width() + 10.) * reveal;
    let axis = view.axis;
    let position = |key: i32| {
        if n == 0 {
            b.center().x
        } else {
            b.left() + b.width() * ((key - first) as f32 / n as f32 - axis.left) / axis.span
        }
    };
    month_ticks(p, b, first, n, axis, position);
    let plot = p.with_clip_rect(b.expand(4.));
    for &(key, v) in series {
        let x = position(key);
        let pt = pos2(x, y(v));
        if x <= front
            && b.expand(0.1).contains(pt)
            && let Some(cursor) = view.pointer
        {
            let distance = pt.distance(cursor);
            if distance < nearest {
                nearest = distance;
                hover = Some((key, v, pt));
            }
        }
        if let Some((k, a)) = prev
            && k + 1 == key
            && front > a.x
            && x >= b.left()
            && a.x <= b.right()
        {
            let fraction = ((front - a.x) / (x - a.x)).min(1.);
            plot.line_segment([a, a.lerp(pt, fraction)], (2., tone().a));
        }
        if n as f32 * axis.span < 36. && x < front + 5. && b.expand(0.1).contains(pt) {
            let opacity = ((front - x + 5.) / 10.).clamp(0., 1.);
            let mut dot = plot.clone();
            dot.multiply_opacity(opacity);
            dot.circle(pt, 3. * opacity, tone().a, (1., tone().surface));
        }
        prev = Some((key, pt));
    }
    if let Some(((key, v, pt), alpha)) =
        motion::popup(p.ctx(), Id::new(("month-tip", first, n)), hover, 0.13, 0.12)
    {
        let mut p = p.clone();
        p.multiply_opacity(alpha);
        let t = tone();
        p.circle(pt, 9., t.a.gamma_multiply(0.22), Stroke::NONE);
        p.circle(pt, 4.5, t.a, (1.5, t.surface));
        let value = format!(
            "{} {}   ·   {} {}",
            label(key, 1),
            key / 12,
            locale::number(format!("{v:.1}")),
            u.label(0)
        );
        let galley = p.layout_no_wrap(value, font(13.), t.ink);
        let size = galley.size() + vec2(20., 12.);
        let x = (pt.x - size.x / 2.).clamp(b.left() - 12., b.right() + 6. - size.x);
        let y = if pt.y - size.y - 13. < b.top() - 6. {
            pt.y + 14.
        } else {
            pt.y - size.y - 14.
        };
        let tip = Rect::from_min_size(pos2(x, y), size);
        p.rect(tip, 7, t.paper, (1., t.edge), StrokeKind::Inside);
        p.galley(tip.min + vec2(10., 6.), galley, t.ink);
    }
}
fn mirrored(ui: &mut Ui, b: Rect, s: &[Series], names: &[String], view: PlotView, reveal: f32) {
    let p = ui.painter();
    let Some(lo) = s.iter().flatten().map(|v| v.0).min() else {
        return;
    };
    let hi = s.iter().flatten().map(|v| v.0).max().unwrap();
    let count = (hi - lo + 1) as f32;
    let dx = b.width() / (count * view.axis.span);
    let x = |k: i32| b.left() + (k as f32 - lo as f32 + 0.5 - view.axis.left * count) * dx;
    let inches = units::current().rain == 1;
    let step = tick(
        (s.iter().flatten().fold(0_f64, |v, pt| v.max(pt.1)) / 3.).max(if inches {
            0.01
        } else {
            1.
        }),
    );
    let h = b.height() / 6.;
    let zero = b.center().y;
    for i in -3i32..=3 {
        let y = zero + i as f32 * h;
        end(
            p,
            b.left() - 10.,
            y,
            ticks(step * i.abs() as f64),
            12.,
            tone().mute,
        );
        p.hline(
            b.x_range(),
            y,
            (1., if i == 0 { white(100) } else { tone().grid }),
        );
    }
    let first = lo + (count * view.axis.left).floor() as i32;
    let last = hi.min(first + (count * view.axis.span).ceil() as i32);
    let mut next = b.left();
    let mut mo = 0;
    for k in first..=last {
        let Some(d) = NaiveDate::from_num_days_from_ce_opt(k) else {
            continue;
        };
        let px = x(k);
        if !b.x_range().contains(px) {
            continue;
        }
        if d.month() != mo {
            mo = d.month();
            p.extend(Shape::dashed_line(
                &[pos2(px, b.top()), pos2(px, b.bottom())],
                (1., white(21)),
                2.,
                5.,
            ));
        }
        let (tx, lbl) = if dx < 1.5 {
            (
                px,
                format!("{} {}", locale::month(d.month0() as usize), d.format("%y")),
            )
        } else if dx < 8. {
            (px + 14. * dx, locale::month(d.month0() as usize).into())
        } else {
            (px, locale::short_date(d))
        };
        if (dx >= 8. || d.day() == 1 || k == lo) && tx >= next && tx <= b.right() + 3. {
            center(p, pos2(tx, b.bottom() + 21.), lbl, 12., tone().mute);
            next = tx + if dx < 1.5 { 62. } else { 44. };
        }
    }
    let painter = p.with_clip_rect(b);
    let hover = motion::popup(
        p.ctx(),
        Id::new(("rain-tip", lo, hi)),
        view.pointer,
        0.13,
        0.12,
    );
    let selected =
        hover.map(|(pt, _)| lo + ((pt.x - b.left()) / dx + view.axis.left * count).floor() as i32);
    let mut overlay = painter.clone();
    overlay.multiply_opacity(hover.map_or(0., |(_, alpha)| alpha));
    if let Some(k) = selected {
        overlay.vline(x(k), b.y_range(), (1., tone().mute));
    }
    let mut details = vec![];
    for (i, set) in s.iter().enumerate() {
        let col = colors()[i];
        let sign = if i == 0 { -1. } else { 1. };
        let y = |v: f64| zero + sign * (v / step) as f32 * h * reveal;
        let from = set.partition_point(|v| v.0 < first);
        let to = set.partition_point(|v| v.0 <= last);
        let visible = &set[from..to];
        for &(k, v) in visible {
            if v > 0. {
                painter.line_segment(
                    [pos2(x(k), zero), pos2(x(k), y(v))],
                    ((dx * 0.78).clamp(0.7, 16.), col),
                );
            }
            if Some(k) == selected {
                details.push((i, v));
            }
        }
        if let Some(&(k, v)) = visible.iter().max_by(|a, b| a.1.total_cmp(&b.1))
            && v > 0.
        {
            let mut painter = painter.clone();
            painter.multiply_opacity(1. - hover.map_or(0., |(_, alpha)| alpha));
            let at = pos2(x(k), y(v));
            painter.circle_filled(at, 3.2, col);
            let day = locale::short_date(NaiveDate::from_num_days_from_ce_opt(k).unwrap());
            let py = (at.y + sign * 22.).clamp(b.top() + 10., b.bottom() - 10.);
            let tx = at.x.clamp(b.left() + 86., b.right() - 86.);
            let box_r = Rect::from_center_size(pos2(tx, py), vec2(145., 19.));
            painter.rect_filled(box_r, 4, tone().surface.gamma_multiply(0.89));
            center(
                &painter,
                box_r.center(),
                format!(
                    "{day} · {} {}",
                    locale::number(if inches {
                        format!("{v:.2}")
                    } else {
                        format!("{v:.1}")
                    }),
                    view.unit
                ),
                12.,
                col,
            );
        }
        text(
            p,
            b.left() + 12.,
            zero + sign * (b.height() / 2. - 20.),
            &names[i],
            14.,
            col,
        );
    }
    if let Some(k) = selected
        && !details.is_empty()
    {
        let p = &overlay;
        let x = (x(k) + 14.).min(b.right() - 200.);
        let box_r = r(x, b.top() + 56., 196., 86.);
        p.rect(box_r, 9, tone().paper, (1., white(51)), StrokeKind::Inside);
        text(
            p,
            x + 12.,
            box_r.top() + 16.,
            locale::date(NaiveDate::from_num_days_from_ce_opt(k).unwrap()),
            12.,
            tone().ink,
        );
        for (j, (i, v)) in details.iter().enumerate() {
            let y = box_r.top() + 40. + j as f32 * 22.;
            text(p, x + 12., y, &names[*i], 12., colors()[*i]);
            end(
                p,
                x + 182.,
                y,
                format!(
                    "{} {}",
                    locale::number(if inches {
                        format!("{v:.3}")
                    } else {
                        format!("{v:.2}")
                    }),
                    view.unit
                ),
                12.,
                tone().ink,
            );
        }
    }
}
fn navigation(
    ui: &mut Ui,
    c: &Canvas,
    timeline: &mut zoom::Timeline,
    id: &'static str,
    area: Rect,
    n: i32,
    y: f32,
) -> PlotView {
    timeline.update(ui.ctx());
    let minimum = (2. / (n.max(1) as f32)).min(1.);
    let response = ui.interact(area, Id::new(id), Sense::click_and_drag());
    let pointer = timeline.interact(ui, &response, area, minimum);
    for (i, icon) in [7, 6, 12].into_iter().enumerate() {
        if c.button(
            ui,
            r(area.right() - 94. + 34. * i as f32, y - 15., 30., 30.),
            Some(icon),
            "",
            Kind::Plain,
        ) {
            if i == 2 {
                timeline.reset(ui.ctx());
            } else {
                timeline.scale(
                    ui.ctx(),
                    if i == 0 { 1. / 1.5 } else { 1.5 },
                    minimum,
                    0.5,
                    false,
                );
            }
        }
    }
    PlotView {
        axis: timeline.view,
        pointer,
        unit: "",
    }
}
fn locations_map(c: &Canvas, q: Query, b: Rect) {
    let p = &c.p;
    p.image(
        c.art.mini(p.ctx(), c.art.theme_id),
        b,
        r(0., 0., 1., 1.),
        Color32::WHITE,
    );
    let merc = |v: f64| v.to_radians().tan().asinh().to_degrees();
    let points = [Some(q.primary), q.comparison].map(|loc| {
        loc.map(|place| {
            let (_, lat, lon) = place.info();
            let name = if let Location::City(i) = place {
                locale::city(i)
            } else {
                ""
            };
            let pt = b.center()
                + vec2((lon - 31.3) as f32, (merc(48.57) - merc(lat)) as f32) * (b.height() / 13.4);
            (pt, (!place.custom()).then_some(name))
        })
    });
    let mut occupied: Vec<_> = points
        .iter()
        .flatten()
        .map(|(pt, _)| Rect::from_center_size(*pt, Vec2::splat(15.)))
        .collect();
    if let [Some((a, _)), Some((z, _))] = &points
        && a.distance(*z) > 1.
    {
        p.extend(Shape::dashed_line(&[*a, *z], (1., tone().mute), 3., 3.));
    }
    for (i, (pt, name)) in points.iter().flatten().enumerate() {
        p.circle(*pt, 4.6, colors()[i], (1.6, tone().surface));
        if let Some(name) = name {
            let size = p
                .layout_no_wrap(name.to_string(), font(11.), tone().ink)
                .size()
                + vec2(6., 2.);
            let below = points[1 - i]
                .as_ref()
                .is_some_and(|(other, _)| pt.y > other.y);
            let preferred =
                Rect::from_center_size(*pt + vec2(0., if below { 17. } else { -17. }), size);
            let rect = if b.shrink(3.).contains_rect(preferred)
                && occupied.iter().all(|a| !a.intersects(preferred))
            {
                Some(preferred)
            } else {
                map::place_label(*pt, size, 9., &occupied, b).or_else(|| {
                    // Two towns along the same coast may have no room below.
                    // Try the outer sides of the pair and keep the text in bounds.
                    let other = points[1 - i].as_ref().map_or(*pt, |v| v.0);
                    let first = if pt.x < other.x { -1. } else { 1. };
                    let half = size * 0.5 + Vec2::splat(3.);
                    let envelope = occupied.iter().copied().fold(Rect::NOTHING, Rect::union);
                    [first, -first]
                        .into_iter()
                        .map(|sign| {
                            let edge = if sign < 0. {
                                envelope.left()
                            } else {
                                envelope.right()
                            };
                            let center = pos2(edge + sign * (size.x / 2. + 3.), pt.y)
                                .clamp(b.min + half, b.max - half);
                            Rect::from_center_size(center, size)
                        })
                        .find(|rect| occupied.iter().all(|a| !a.intersects(*rect)))
                })
            };
            if let Some(rect) = rect {
                occupied.push(rect.expand(2.));
                map::caption(p, rect.center(), name, 11., tone().ink);
            }
        }
    }
}
const CITY_HEADING: f32 = 30.;

// Split the available space evenly, letting a longer name use the shorter one's spare room.
fn comparison_widths(wanted: [f32; 2], available: f32) -> [f32; 2] {
    let half = available / 2.;
    let [a, b] = wanted;
    [
        a.min(available - b.min(half)),
        b.min(available - a.min(half)),
    ]
}

impl State {
    pub fn atlas_analysis(&mut self, ui: &mut Ui, c: &Canvas) {
        let (w, h) = (ui.max_rect().width(), ui.max_rect().height());
        let trend = self.page == Page::Trends;
        let mut fx = Motion::new(self, &c.p);
        let p = &c.p;
        fx.header(self);
        let mut x = 138.;
        let places = if trend {
            vec![self.trends.city]
        } else {
            vec![self.query.primary, self.query.comparison]
        };
        let loaded = if trend {
            self.trends.current().is_some()
        } else {
            self.current().is_some()
        };
        let selected = if trend {
            self.trends.city.is_some()
        } else {
            self.query.primary.is_some()
        };
        let location_size = vec2(174., 43.);
        let action_size = if !selected && !loaded {
            location_size
        } else {
            vec2(if locale::uk() { 154. } else { 130. }, 36.)
        };
        let action_left = w - 88. - action_size.x;
        let action_rect =
            Rect::from_min_size(pos2(action_left, 50. - action_size.y / 2.), action_size);
        let mut fields: Vec<_> = places
            .iter()
            .enumerate()
            .map(|(i, loc)| {
                let title = loc.map(|a| self.addresses.name(a)).unwrap_or_else(|| {
                    if i == 0 {
                        tr("Select location").into()
                    } else {
                        tr("Add location").into()
                    }
                });
                let width = p
                    .layout_no_wrap(title.clone(), font(CITY_HEADING), tone().ink)
                    .size()
                    .x
                    + 40.;
                (title, width)
            })
            .collect();
        let date_width = if trend { 134. } else { 224. };
        // Leave room for the divider, date picker and gap before the action.
        let available = action_left - x - 33. - 18. - date_width - 16.;
        let coords = self.trends.city.filter(|_| trend).map(|city| {
            let (_, lat, lon) = city.info();
            let label = locale::coords(lat, lon, 2);
            let width = p
                .layout_no_wrap(label.clone(), font(13.), tone().mute)
                .size()
                .x
                + 24.;
            (label, width)
        });
        if trend {
            let reserved = coords.as_ref().map_or(0., |(_, width)| *width);
            fields[0].1 = fields[0].1.min(available - 16. - reserved);
        } else {
            // Two markers, field gaps and swap button.
            let widths = comparison_widths(
                [fields[0].1, fields[1].1],
                available - 2. * (20. + 16.) - 58.,
            );
            for ((_, field_width), width) in fields.iter_mut().zip(widths) {
                *field_width = width;
            }
        }
        let mut names = Vec::new();
        for (i, (title, width)) in fields.iter().enumerate() {
            if i == 1 {
                if c.button(ui, r(x, 32., 36., 36.), Some(1), "", Kind::Plain)
                    && self.query.comparison.is_some()
                {
                    std::mem::swap(&mut self.query.primary, &mut self.query.comparison);
                }
                x += 58.;
            }
            if !trend {
                dot(p, x + 4., 50., colors()[i]);
                x += 20.;
            }
            self.atlas_field(
                ui,
                c,
                r(x, 23., *width, 54.),
                if trend {
                    Menu::TrendCity
                } else if i == 0 {
                    Menu::City
                } else {
                    Menu::Compare
                },
                title,
                CITY_HEADING,
            );
            x += width + 16.;
            names.push(address::fit(p, title, 12., 84.));
        }
        if let Some((label, width)) = coords {
            text(p, x, 50., label, 13., tone().mute);
            x += width;
        }
        p.vline(x, 37. ..=63., (1., white(44)));
        x += 33.;
        let [start, stop] = self.trends.years;
        self.atlas_field(
            ui,
            c,
            r(x + 18., 27., date_width, 44.),
            if trend { Menu::Years } else { Menu::Period },
            &if trend {
                format!("{start} – {stop}")
            } else {
                atlas::date_range(self.query)
            },
            14.,
        );
        if c.button(
            ui,
            action_rect,
            Some(if loaded { 19 } else { 10 }),
            if loaded {
                "Export CSV"
            } else if selected {
                "Load data"
            } else {
                "Select location"
            },
            if loaded { Kind::Normal } else { Kind::Gold },
        ) {
            if loaded {
                self.export_requested = true;
            } else {
                self.load(ui.ctx(), trend);
            }
        }
        if c.button(ui, r(w - 78., 32., 38., 36.), Some(3), "", Kind::Normal) {
            self.save(false);
        }
        let metric = if trend {
            &mut self.trends.metric
        } else {
            &mut self.metric
        };
        let mut left = 138.;
        for (i, m) in METRICS.iter().enumerate() {
            let width = if locale::uk() {
                p.layout_no_wrap(tr(m).to_owned(), font(15.), tone().ink)
                    .size()
                    .x
                    + 30.
            } else {
                [113., 114., 60., 112.][i]
            };
            if atlas::tab(
                ui,
                c,
                r(left, 92., width, 54.),
                Some(14 + i),
                m,
                *metric == i,
            ) {
                *metric = i;
                self.analyze_zoom = Default::default();
                self.trends.zoom = Default::default();
            }
            left += width + 31.;
        }
        if trend {
            end(p, w - 178., 119., "Baseline", 13., tone().mute);
            if ui.rect_contains_pointer(r(w - 270., 101., 235., 36.)) {
                egui_tooltip(ui, BASE_HINT);
            }
            let [a, b] = self.trends.base;
            self.atlas_field(
                ui,
                c,
                r(w - 158., 101., 122., 36.),
                Menu::Baseline,
                &format!("{a} – {b}"),
                13.,
            );
        } else if let Some(rep) = self.current() {
            let n = rep
                .cities
                .iter()
                .map(|d| {
                    d.series(self.metric)
                        .iter()
                        .filter(|s| s.1.is_some())
                        .count()
                })
                .min()
                .unwrap_or(0);
            let total = rep.cities[0].daily.len();
            end(
                p,
                w - 40.,
                119.,
                if n == total {
                    locale::msg(
                        if rep.cities.len() == 2 {
                            "{0} in both locations"
                        } else {
                            "{0} with data"
                        },
                        &[&locale::days(n)],
                    )
                } else {
                    locale::msg(
                        "Coverage  {0} / {1} days",
                        &[&n.to_string(), &total.to_string()],
                    )
                },
                13.,
                tone().mute,
            );
        }
        fx.result(55., vec2(0., 6.));
        if !loaded {
            let mid = pos2((96. + w - SIDE) * 0.5, (h + 90.) / 2.);
            c.icon(
                if trend { 2 } else { 1 },
                mid - vec2(0., 83.),
                39.,
                tone().tab,
            );
            center(
                p,
                mid - vec2(0., 26.),
                if trend {
                    "Explore climate trends"
                } else {
                    "Compare climate data"
                },
                25.,
                tone().ink,
            );
            center(
                p,
                mid + vec2(0., 15.),
                if selected {
                    "Load observations for the selected period."
                } else {
                    "Select a location in Ukraine to begin."
                },
                14.,
                tone().mute,
            );
            if c.button(
                ui,
                Rect::from_center_size(mid + vec2(0., 82.), location_size),
                Some(10),
                if selected {
                    "Load data"
                } else {
                    "Select location"
                },
                Kind::Gold,
            ) {
                self.load(ui.ctx(), trend);
            }
            text(
                p,
                w - SIDE + 32.,
                191.,
                if trend { "Climate trend" } else { "Summary" },
                17.,
                tone().ink,
            );
            text(p, w - SIDE + 32., 255., "—", 32., tone().mute);
            return;
        }
        if trend {
            self.atlas_trend(ui, c, &mut fx)
        } else {
            self.atlas_compare(ui, c, &mut fx, &names)
        }
    }

    fn atlas_compare(&mut self, ui: &mut Ui, c: &Canvas, fx: &mut Motion<'_>, names: &[String]) {
        let p = &c.p;
        let w = ui.max_rect().width();
        let h = ui.max_rect().height();
        let right = w - SIDE - 42.;
        let split = 560. + (h - 900.) * 0.57;
        let m = self.metric;
        let u = units::current();
        let unit = u.label(m);

        let agg = self.aggregation.min(3);
        let aggregate = ["Daily", "Monthly", "Seasonal", "Yearly"];
        let title = format!(
            "{}   ·   {unit}",
            tr(&format!("{} {}", aggregate[agg], METRICS[m].to_lowercase()))
        );
        let width = p
            .layout_no_wrap(title.clone(), font(20.), tone().ink)
            .size()
            .x
            + 33.;
        self.atlas_field(
            ui,
            c,
            r(138., 172., width, 38.),
            Menu::Aggregation,
            &title,
            20.,
        );
        let report = self.report.as_ref().unwrap();
        let cities = &report.cities;
        let mut plots = [
            (agg, r(175., 239., right - 175., split - 288.)),
            (1, r(175., split + 86., right - 175., h - split - 176.)),
        ];
        if agg == 1 {
            plots[1].0 = 3;
        }
        for (i, (period, b)) in plots.into_iter().enumerate() {
            let mut series = vec![];
            for city in cities {
                series.push(u.series(m, group(city.series(m), period, 0, [1, 9999], m == 1)));
            }
            let n = series.iter().flatten().map(|v| v.0).max().unwrap_or(0)
                - series.iter().flatten().map(|v| v.0).min().unwrap_or(0)
                + 1;
            if i == 1 {
                fx.item(130.);
                line(p, 138., split, right - 138.);
                text(
                    p,
                    138.,
                    split + 43.,
                    format!(
                        "{}   ·   {unit}",
                        tr(&format!(
                            "{} {}",
                            aggregate[period],
                            if m == 1 { "totals" } else { "means" }
                        ))
                    ),
                    20.,
                    tone().ink,
                );
                for (j, name) in names.iter().take(cities.len()).enumerate() {
                    let x = right - 322. + j as f32 * 110.;
                    dot(p, x, split + 43., colors()[j]);
                    text(p, x + 10., split + 43., name, 12., tone().ink);
                }
            }
            let mut view = navigation(
                ui,
                c,
                &mut self.analyze_zoom[i],
                ["atlas-upper", "atlas-lower"][i],
                b,
                n,
                if i == 0 { 191. } else { split + 43. },
            );
            view.unit = unit;
            let reveal = fx.series(
                75. + 110. * i as f32,
                ["top", "bottom"][i],
                (
                    m,
                    period,
                    report.query.primary,
                    report.query.comparison,
                    report.query.start,
                    report.query.end,
                ),
            );
            if i == 0
                && m == 1
                && period == 0
                && cities.len() == 2
                && series.iter().all(|s| !s.is_empty())
            {
                mirrored(ui, b, &series, names, view, reveal)
            } else {
                plot(
                    ui,
                    b,
                    &series,
                    period,
                    if i == 1 || m == 1 {
                        Plot::Bars(view)
                    } else {
                        Plot::Lines(view)
                    },
                    reveal,
                    names,
                );
            }
        }
        fx.panel(65., vec2(6., 0.));
        let x = w - SIDE + 32.;
        let q = report.query;
        let annual = q.start.ordinal() == 1
            && q.end.month() == 12
            && q.end.day() == 31
            && q.start.year() == q.end.year();
        text(
            p,
            x,
            187.,
            [
                "Mean temperature",
                "Total precipitation",
                "Mean wind speed",
                "Mean daily solar energy",
            ][m],
            16.,
            tone().ink,
        );
        if annual {
            end(p, w - 32., 187., q.start.year(), 13., tone().mute);
        }
        let summaries: Vec<_> = cities.iter().map(metrics).collect();
        let values: Vec<_> = cities
            .iter()
            .zip(&summaries)
            .map(|(city, stats)| {
                let raw = if m == 1 {
                    stats[0]
                } else {
                    mean(city.series(m))
                };
                raw.map(|v| u.value(m, v))
            })
            .collect();
        let precision = if m == 3
            || (m == 1 && u.rain == 1)
            || matches!(values.as_slice(),[Some(a),Some(b)] if (b-a).abs()<0.1)
        {
            2
        } else {
            1
        };
        let mut rows = vec![];
        for (i, city) in cities.iter().enumerate() {
            let stats = summaries[i];
            let col = x + i as f32 * 165.;
            let value = values[i];
            dot(p, col + 4., 228., colors()[i]);
            text(p, col + 17., 228., &names[i], 14., tone().ink);
            let v = value.map_or_else(
                || "—".to_owned(),
                |v| locale::number(format!("{v:.precision$}")),
            );
            let mut size = if unit.chars().count() > 3 || v.len() >= 6 {
                24.
            } else {
                34.
            };
            let unit_size = if m == 3 { 13. } else { 16. };
            let max_width = 138.
                - 6.
                - p.layout_no_wrap(unit.to_owned(), font(unit_size), tone().mute)
                    .size()
                    .x;
            while size > 16.
                && p.layout_no_wrap(v.clone(), font(size), tone().ink).size().x > max_width
            {
                size -= 1.;
            }
            let number = p.text(
                pos2(col, 265.),
                Align2::LEFT_CENTER,
                v,
                font(size),
                tone().ink,
            );
            text(
                p,
                number.right() + 6.,
                265. + size * 0.18,
                unit,
                unit_size,
                tone().mute,
            );
            rows.push([
                stats[1],
                city.series(1)
                    .iter()
                    .filter_map(|v| v.1)
                    .reduce(f64::max)
                    .map(|v| u.value(1, v)),
                mean(&city.daily).map(|v| u.value(0, v)),
                stats[5],
                stats[2].map(|v| u.value(2, v)),
                stats[6],
                stats[3].map(|v| u.value(3, v)),
            ]);
        }
        if let [Some(a), Some(b)] = values.as_slice() {
            let diff = *b - *a;
            let narrative = m == 1
                && diff.abs() >= 0.1
                && names[1].chars().count() <= 11
                && names[0].chars().count() <= 11
                && rows[0][0] != rows[1][0]
                && rows.iter().all(|row| row[0].is_some());
            let desc = if (locale::uk() || u.rain == 1) && narrative {
                format!(
                    "{} − {}   {} {unit}",
                    names[1],
                    names[0],
                    locale::number(display_difference(diff, precision))
                )
            } else if narrative {
                locale::msg(
                    if diff >= 0. {
                        "{0} recorded {1} mm more precipitation"
                    } else {
                        "{0} recorded {1} mm less precipitation"
                    },
                    &[&names[1], &locale::number(format!("{:.1}", diff.abs()))],
                )
            } else {
                format!(
                    "{}   {} {unit}",
                    tr("Difference"),
                    locale::number(display_difference(diff, precision))
                )
            };
            text(
                p,
                x,
                314.,
                address::fit(p, &desc, 14., 303.),
                14.,
                tone().ink,
            );
            let sentence = if m == 1
                && let (Some(a), Some(b)) = (rows[0][0], rows[1][0])
            {
                if narrative && !locale::uk() && u.rain == 0 {
                    locale::msg(
                        if b >= a {
                            "than {0}, with {1} more wet days."
                        } else {
                            "than {0}, with {1} fewer wet days."
                        },
                        &[&names[0], &format!("{:.0}", (b - a).abs())],
                    )
                } else {
                    format!(
                        "{}   {:+.0}",
                        locale::msg("Wet days ≥ {0}", &[&u.wet_threshold()]),
                        b - a
                    )
                }
            } else {
                "Second location minus first".to_string()
            };
            text(p, x, 338., sentence, 13., tone().mute);
        } else {
            text(
                p,
                x,
                315.,
                if unit.chars().count() > 4 {
                    unit
                } else {
                    "Selected period"
                },
                13.,
                tone().mute,
            );
        }
        locations_map(c, q, r(x, 360., 303., 150.));
        line(p, x, 530., 303.);
        text(p, x, 556., "Details", 16., tone().ink);
        for (i, name) in names.iter().take(cities.len()).enumerate() {
            end(
                p,
                w - 99. + 67. * i as f32,
                556.,
                address::fit(p, name, 13., 65.),
                13.,
                colors()[i],
            );
        }
        for (j, name) in [
            locale::msg("Wet days ≥ {0}", &[&u.wet_threshold()]),
            locale::msg("Wettest day, {0}", &[u.label(1)]),
            locale::msg("Mean temp., {0}", &[u.label(0)]),
            locale::msg("Days with mean < {0}", &[&u.freezing()]),
            locale::msg("Mean wind, {0}", &[u.label(2)]),
            tr("Mean humidity, %").to_string(),
            locale::msg("Mean solar, {0}", &[u.label(3)]),
        ]
        .iter()
        .enumerate()
        {
            let y = 596.
                + j as f32 * ((h - 660.) / 6.).min(54.)
                + (j as f32 - 3.) * interface::density() * 5.;
            let size = if p
                .layout_no_wrap(name.clone(), font(13.), tone().mute)
                .size()
                .x
                > 179.
            {
                11.5
            } else {
                13.
            };
            text(p, x, y, name, size, tone().mute);
            if j == 0 && ui.rect_contains_pointer(r(x, y - 14., 303., 28.)) {
                egui_tooltip(
                    ui,
                    "A wet day has at least 1 mm of precipitation (about 0.03937 in).",
                );
            }
            if j == 3 && ui.rect_contains_pointer(r(x, y - 14., 303., 28.)) {
                egui_tooltip(
                    ui,
                    &locale::msg(
                        "Days with a daily mean air temperature below {0}. Days with missing data are excluded.",
                        &[&u.freezing()],
                    ),
                );
            }
            for (i, row) in rows.iter().enumerate() {
                let s = row[j].map_or("—".into(), |v| {
                    if j == 0 || j == 3 {
                        format!("{v:.0}")
                    } else if j == 6 || (j == 1 && u.rain == 1) {
                        format!("{v:.2}")
                    } else {
                        format!("{v:.1}")
                    }
                });
                end(
                    p,
                    w - 99. + 67. * i as f32,
                    y,
                    locale::number(s),
                    13.,
                    tone().ink,
                );
            }
        }
    }
    fn atlas_trend(&mut self, ui: &mut Ui, c: &Canvas, fx: &mut Motion<'_>) {
        let u = units::current();
        let p = &c.p;
        let w = ui.max_rect().width();
        let h = ui.max_rect().height();
        let right = w - SIDE - 42.;
        let split = 565. + (h - 900.) * 0.58;
        let title = p.text(
            pos2(138., 190.),
            Align2::LEFT_CENTER,
            format!(
                "{}  ·  {}",
                tr(&format!(
                    "Mean {}",
                    METRICS[self.trends.metric].to_lowercase()
                )),
                u.daily_label(self.trends.metric)
            ),
            font(if self.trends.metric == 3 { 17. } else { 20. }),
            tone().ink,
        );
        let season = ["Annual", "Winter", "Spring", "Summer", "Autumn"][self.trends.season];
        self.atlas_field(
            ui,
            c,
            r(title.right() + 24., 171., 100., 38.),
            Menu::Season,
            season,
            14.,
        );
        let Some((t, stats)) = self.trends.prepare() else {
            return;
        };
        let avg = |s: &Series| s.iter().map(|v| v.1).sum::<f64>() / s.len() as f64;
        if stats.all.is_empty() || stats.base.is_empty() {
            center(
                p,
                pos2(540., 440.),
                "No data in this period or baseline",
                16.,
                tone().mute,
            );
            return;
        }
        let baseline = u.value(t.metric, avg(&stats.base));
        let converted = u.series(t.metric, stats.all.clone());
        let all = &converted;
        let inches = t.metric == 1 && u.rain == 1;
        let decimals = if inches { 3 } else { 1 };
        let slope_digits = if inches { 4 } else { 2 };
        let mut zoom = t.zoom;
        let n = t.years[1] - t.years[0] + 1;
        let a = r(175., 237., right - 175., split - 290.);
        let b = r(175., split + 78., right - 175., h - split - 166.);
        let mut view = navigation(ui, c, &mut zoom, "atlas-trend", a, n, 190.);
        view.unit = u.daily_label(t.metric);
        let response = ui.interact(b, Id::new("atlas-anomaly"), Sense::click_and_drag());
        let pointer = zoom.interact(ui, &response, b, (2. / n as f32).min(1.));
        view.axis = zoom.view;
        for (i, (label, col)) in [
            ("Mean".to_string(), tone().b),
            ("Trend".into(), tone().a),
            (
                format!(
                    "{} {}",
                    tr(if locale::uk() { "Base" } else { "Baseline" }),
                    locale::number(format!("{baseline:.decimals$}"))
                ),
                tone().mute,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = right - 382.
                + if locale::uk() {
                    [0., 96., 178.][i]
                } else {
                    i as f32 * 79.
                };
            if i == 2 && ui.rect_contains_pointer(r(x, 178., 130., 24.)) {
                egui_tooltip(ui, BASE_HINT);
            }
            let pts = [pos2(x, 190.), pos2(x + 18., 190.)];
            p.extend(Shape::dashed_line(&pts, (1.8, col), [18., 5., 2.][i], 3.));
            text(p, x + 24., 190., label, 12., tone().ink);
        }
        let reveal = fx.series(120., "atlas-years", stats.filters);
        plot(
            ui,
            a,
            std::slice::from_ref(all),
            3,
            Plot::Annual(baseline, view),
            reveal,
            &[],
        );
        fx.item(130.);
        line(p, 138., split, right - 138.);
        if ui.rect_contains_pointer(r(138., split + 19., right - 138., 36.)) {
            egui_tooltip(
                ui,
                "Anomaly is the yearly value minus the baseline mean. Positive values are above that mean.",
            );
        }
        text(
            p,
            138.,
            split + 37.,
            format!(
                "{}  ·  {}",
                tr(&format!("{} anomalies", METRICS[t.metric])),
                u.daily_label(t.metric)
            ),
            20.,
            tone().ink,
        );
        end(
            p,
            right,
            split + 37.,
            locale::msg(
                "Relative to the {0}–{1} mean",
                &[&t.base[0].to_string(), &t.base[1].to_string()],
            ),
            13.,
            tone().mute,
        );
        let delta = all.iter().map(|(k, v)| (*k, *v - baseline)).collect();
        plot(
            ui,
            b,
            &[delta],
            3,
            Plot::Anomalies(PlotView {
                axis: zoom.view,
                pointer,
                unit: view.unit,
            }),
            fx.trend(170.),
            &[],
        );
        fx.panel(65., vec2(5., 0.));
        let x = w - SIDE + 32.;
        let unit = u.daily_label(t.metric);
        text(
            p,
            x,
            187.,
            format!("{} trend", METRICS[t.metric]),
            16.,
            tone().ink,
        );
        let mean = avg(all);
        if let Some((m, q)) = fit(all) {
            let ss = all.iter().map(|(_, v)| (v - mean).powi(2)).sum::<f64>();
            let err = all
                .iter()
                .map(|(k, v)| (v - (m * *k as f64 + q)).powi(2))
                .sum::<f64>();
            summary(
                p,
                x,
                239.,
                &format!("{:+.slope_digits$}", m * 10.),
                &format!("{unit} / {}", tr("decade")),
                if unit.chars().count() > 4 { 30. } else { 43. },
                tone().tab,
            );
            if ui.rect_contains_pointer(r(x, 266., 303., 32.)) {
                egui_tooltip(
                    ui,
                    "R² is the share of variation in yearly values explained by the linear trend. A value near 1 means a closer fit.",
                );
            }
            text(
                p,
                x,
                282.,
                locale::msg(
                    "Linear trend over {0}   ·   R² {1}",
                    &[
                        &locale::count(all.len(), "year", "years.few", "years"),
                        &if ss > 1e-9 {
                            locale::number(format!("{:.2}", 1. - err / ss))
                        } else {
                            "—".into()
                        },
                    ],
                ),
                13.,
                tone().mute,
            );
        } else {
            text(p, x, 244., "Insufficient observations", 14., tone().mute);
        }
        line(p, x, 316., 303.);
        for (i, (name, (yr, v))) in [
            ("Mean", (0, mean)),
            (
                "Highest mean",
                *all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap(),
            ),
            (
                "Lowest mean",
                *all.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 352. + 37. * i as f32 + (i as f32 - 1.) * interface::density() * 6.;
            text(p, x, y, name, 14., tone().mute);
            if yr > 0 {
                text(p, x + 128., y, yr, 13., tone().mute);
            }
            end(
                p,
                w - 32.,
                y,
                locale::number(format!("{v:.decimals$} {unit}")),
                13.,
                tone().ink,
            );
        }
        line(p, x, 461., 303.);
        text(p, x, 498., "Seasonal trends", 16., tone().ink);
        end(
            p,
            w - 32.,
            498.,
            format!("{unit} / {}", tr("decade")),
            12.,
            tone().mute,
        );
        let peak = stats
            .slopes
            .iter()
            .flatten()
            .fold(0.001_f64, |a, b| a.max(b.abs()));
        for (i, name) in ["Winter", "Spring", "Summer", "Autumn"].iter().enumerate() {
            let y = 542. + 39. * i as f32 + (i as f32 - 1.5) * interface::density() * 6.;
            text(p, x, y, name, 14., tone().mute);
            p.rect_filled(r(x + 76., y - 3., 162., 6.), 1, tone().grid);
            if let Some(v) = stats.slopes[i] {
                p.rect_filled(
                    r(x + 76., y - 3., 162. * (v.abs() / peak) as f32 * reveal, 6.),
                    1,
                    if v >= 0. { tone().a } else { tone().b },
                );
                end(
                    p,
                    w - 32.,
                    y,
                    locale::number(format!("{:+.slope_digits$}", v * u.scale(t.metric))),
                    14.,
                    tone().ink,
                );
            }
        }
        line(p, x, 694., 303.);
        text(
            p,
            x,
            730.,
            if n == 20 {
                "Decade averages"
            } else {
                "Period averages"
            },
            16.,
            tone().ink,
        );
        let mid = (t.years[0] + t.years[1]) / 2;
        for (i, (lo, hi)) in [(t.years[0], mid), (mid + 1, t.years[1])]
            .into_iter()
            .enumerate()
        {
            if lo > hi {
                continue;
            }
            let vals = all
                .iter()
                .copied()
                .filter(|v| v.0 >= lo && v.0 <= hi)
                .collect::<Series>();
            let left = x + i as f32 * 170.;
            text(p, left, 768., format!("{lo} – {hi}"), 13., tone().mute);
            if !vals.is_empty() {
                text(
                    p,
                    left,
                    800.,
                    locale::number(format!("{:.decimals$} {unit}", avg(&vals))),
                    if t.metric == 3 && locale::uk() {
                        12.
                    } else if unit.chars().count() > 4 {
                        15.
                    } else {
                        22.
                    },
                    tone().ink,
                );
            }
        }
        text(
            p,
            x,
            842.,
            locale::msg(
                "{0} · {1} missing",
                &[
                    &locale::days(stats.coverage.0),
                    &stats.coverage.1.to_string(),
                ],
            ),
            12.,
            tone().mute,
        );
        self.trends.zoom = zoom;
    }
}

#[cfg(test)]
mod atlas_chart_tests {
    use super::*;
    #[test]
    fn location_actions_match_and_page_headers_fade_once() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        app.state.query = Selection::default();
        app.state.trends.city = None;
        locale::set(locale::Preferences {
            language: 1,
            ..Default::default()
        });
        let frame = |app: &mut Explorer, time| {
            ctx.run(
                RawInput {
                    time: Some(time),
                    screen_rect: Some(r(0., 0., 1440., 942.)),
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let mut now = 1.;
        for (page, label) in [
            (Page::Analyze, "Select location"),
            (Page::Trends, "Select location"),
            (Page::Saved, "Saved"),
            (Page::Settings, "Settings"),
        ] {
            app.state.page = page;
            frame(&mut app, now);
            let opacity = |out: &FullOutput| {
                out.shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        Shape::Text(t)
                            if t.galley.text() == tr(label) && t.pos.y < 120. && t.pos.x > 100. =>
                        {
                            Some(t.opacity_factor)
                        }
                        _ => None,
                    })
                    .expect("page heading")
            };
            let alpha = opacity(&frame(&mut app, now + 0.15));
            assert!(alpha > 0. && alpha < 1., "{label} opacity {alpha}");
            let out = frame(&mut app, now + 1.);
            assert_eq!(opacity(&out), 1.);
            if matches!(page, Page::Analyze | Page::Trends) {
                let buttons = out
                    .shapes
                    .iter()
                    .filter(|s| matches!(&s.shape, Shape::Rect(b) if b.rect.size()==vec2(174.,43.)))
                    .count();
                assert_eq!(buttons, 2);
            }
            if page == Page::Settings {
                app.state.atlas.tab = atlas::SettingsTab::Interface;
                app.state.entered = now + 1.;
                assert_eq!(opacity(&frame(&mut app, now + 1.1)), 1.);
            }
            now += 2.;
        }
    }
    #[test]
    fn full_size_analysis_headings() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        let place = Location::point(47.13, 37.86);
        let name = "Новоазовський район, Донецька область";
        app.state.addresses.remember(place, format!(", , {name}"));
        app.state.trends.city = Some(place);
        app.state.query = Selection::default();
        for language in [1, 2] {
            locale::set(locale::Preferences {
                language,
                ..Default::default()
            });
            for page in [Page::Analyze, Page::Trends] {
                app.state.page = page;
                let mut output = Default::default();
                for _ in 0..4 {
                    output = ctx.run(
                        RawInput {
                            screen_rect: Some(r(0., 0., 1440., 942.)),
                            ..Default::default()
                        },
                        |ctx| app.frame(ctx),
                    );
                }
                let labels = if page == Page::Analyze {
                    vec![tr("Select location"), tr("Add location")]
                } else {
                    vec![name]
                };
                for label in labels {
                    assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,Shape::Text(t) if t.galley.text()==label && t.galley.job.sections[0].format.font_id.size==font(CITY_HEADING).size)), "missing heading {label}");
                }
            }
        }
    }
    #[test]
    fn comparison_headings_share_space_at_full_size() {
        let ctx = Context::default();
        fonts(&ctx);
        let _ = ctx.run(RawInput::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            let names = ["Kamianets-Podilskyi", "Berdychiv"];
            let wanted = names.map(|name| {
                p.layout_no_wrap(name.into(), font(CITY_HEADING), tone().ink)
                    .size()
                    .x
                    + 40.
            });
            let widths = comparison_widths(wanted, 639.);
            assert_eq!(widths, wanted);
            assert_eq!(
                comparison_widths([wanted[1], wanted[0]], 639.),
                [widths[1], widths[0]]
            );
            assert_eq!(comparison_widths([990., 950.], 640.), [320., 320.]);
        });
    }
    #[test]
    fn small_differences_never_display_as_signed_zero() {
        assert_eq!(display_difference(0.034, 2), "+0.03");
        assert_eq!(display_difference(-0.001, 2), "> −0.01");
        assert_eq!(display_difference(0., 2), "0");
    }
    #[test]
    fn mini_map_keeps_both_labels_clear_for_all_city_pairs() {
        let ctx = Context::default();
        fonts(&ctx);
        let art = Art::new(&ctx);
        let bounds = r(0., 0., 303., 150.);
        for language in [1, 2] {
            locale::set(locale::Preferences {
                language,
                ..Default::default()
            });
            for a in 0..CITIES.len() {
                for z in 0..CITIES.len() {
                    if a == z {
                        continue;
                    }
                    let selection = Selection {
                        primary: Some(Location::City(a)),
                        comparison: Some(Location::City(z)),
                        ..Default::default()
                    };
                    let out = ctx.run(RawInput::default(), |ctx| {
                        let c = Canvas {
                            p: ctx.layer_painter(LayerId::background()),
                            art: &art,
                            uv: None,
                            street_blur: None,
                        };
                        locations_map(&c, selection.request().unwrap(), bounds);
                    });
                    let mut names = Vec::new();
                    let mut markers = Vec::new();
                    for s in out.shapes {
                        match s.shape {
                            Shape::Text(t) if t.fallback_color == tone().ink => {
                                names.push(Rect::from_min_size(t.pos, t.galley.size()))
                            }
                            Shape::Circle(dot) => {
                                markers.push(Rect::from_center_size(dot.center, Vec2::splat(12.)))
                            }
                            _ => {}
                        }
                    }
                    assert_eq!(names.len(), 2, "{a} vs {z}");
                    assert!(!names[0].intersects(names[1]), "{a} vs {z}");
                    for name in names {
                        assert!(bounds.contains_rect(name));
                        assert!(markers.iter().all(|m| !m.intersects(name)), "{a} vs {z}");
                    }
                }
            }
        }
        locale::boot();
    }
}
