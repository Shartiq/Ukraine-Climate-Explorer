use crate::data::{Points, Report};
use crate::theme::{curve, tone, white};
use crate::zoom::Timeline;
use chrono::Days;
use eframe::egui::*;
#[derive(Default, PartialEq, Copy, Clone, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Daily,
    Weekly,
    Monthly,
    Difference,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Query;

    #[test]
    fn grid_stays_inside_the_rounded_frame() {
        let area = Rect::from_min_size(pos2(114., 626.), vec2(372., 171.));
        let radius = f32::from(PLOT_RADIUS);
        for edge in 0..=10 {
            let top = grid_range(area, area.top() + edge as f32);
            let bottom = grid_range(area, area.bottom() - edge as f32);
            assert_eq!(top, bottom);
            let dx = area.left() + radius - (top.start() - 1.);
            assert!(dx.hypot(radius - edge as f32) <= radius + 0.0001);
            assert!(((top.start() - area.left()) - (area.right() - top.end())).abs() < 0.0001);
        }
    }

    #[test]
    fn renders_every_mode_and_resets_difference_for_one_city() {
        let query = Query {
            primary: crate::data::Location::City(0),
            comparison: Some(crate::data::Location::City(1)),
            start: "2024-02-29".parse().unwrap(),
            end: "2024-03-01".parse().unwrap(),
        };
        let report = query
            .build(|_, _| {
                Ok(r#"{"properties":{"parameter":{"T2M":{"20240229":-2,"20240301":3}}}}"#.into())
            })
            .unwrap();
        let ctx = Context::default();
        let mut chart = Chart::default();
        for mode in [Mode::Daily, Mode::Weekly, Mode::Monthly, Mode::Difference] {
            chart.mode = mode;
            chart.reset(true);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 300.))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .show(ctx, |ui| chart.show(ui, &report, &Default::default(), 1.));
            });
            assert!(!output.shapes.is_empty());
            assert_eq!(chart.timeline.view.span, 1.);
        }
        chart.timeline.view.span = 0.3;
        chart.reset(false);
        assert!(chart.mode == Mode::Daily && chart.timeline.view == Default::default());
    }
}
const PLOT_RADIUS: u8 = 10;

// Intersect the grid with the inner edge of the rounded frame, including
// the zero line when it lies close to a corner.
fn grid_range(area: Rect, y: f32) -> std::ops::RangeInclusive<f32> {
    let radius = f32::from(PLOT_RADIUS);
    let edge = (y - area.top()).min(area.bottom() - y).max(0.);
    let dy = (radius - edge).max(0.);
    let inset = radius - (radius * radius - dy * dy).sqrt() + 1.;
    area.left() + inset..=area.right() - inset
}

#[derive(Default)]
pub struct Chart {
    pub mode: Mode,
    timeline: Timeline,
}
impl Chart {
    pub fn reset(&mut self, compare: bool) {
        self.timeline = Timeline::default();
        if !compare && self.mode == Mode::Difference {
            self.mode = Mode::Daily
        }
    }
    pub fn reset_zoom(&mut self, ctx: &Context) {
        self.timeline.reset(ctx);
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: &Report,
        addresses: &crate::address::Addresses,
        reveal: f32,
    ) {
        let label = |place| {
            crate::address::fit(
                ui.painter(),
                crate::data::short_name(&addresses.label(place)),
                12.,
                87.,
            )
        };
        if self.mode == Mode::Difference && r.cities.len() < 2 {
            self.reset(false);
        }
        let mut lines: Vec<(String, Color32, &Points)> = vec![];
        if self.mode == Mode::Difference {
            lines.push((
                format!(
                    "{} − {}",
                    label(r.query.comparison.unwrap()),
                    label(r.query.primary)
                ),
                tone().a,
                &r.difference,
            ));
        } else {
            for (i, (city, color)) in r.cities.iter().zip([tone().hot, tone().cold]).enumerate() {
                lines.push((
                    label(if i == 0 {
                        r.query.primary
                    } else {
                        r.query.comparison.unwrap()
                    }),
                    color,
                    match self.mode {
                        Mode::Weekly => &city.weekly,
                        Mode::Monthly => &city.monthly,
                        _ => &city.daily,
                    },
                ));
            }
        }

        let (outer, response) =
            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let p = ui.painter_at(outer);
        let area = Rect::from_min_max(outer.min + vec2(57., 28.), outer.max - vec2(23., 34.));
        p.rect(
            area,
            PLOT_RADIUS,
            Color32::from_black_alpha(58),
            (1., white(32)),
            StrokeKind::Inside,
        );
        let period = match self.mode {
            Mode::Weekly => "weekly",
            Mode::Monthly => "monthly",
            Mode::Daily => "daily",
            Mode::Difference => "difference",
        };
        for (i, (name, color, _)) in lines.iter().enumerate() {
            let label = if name.len() > 8 {
                format!("{name} – {period} °C")
            } else {
                format!("{name} – {period} temperature")
            };
            let galley = p.layout_no_wrap(label, FontId::proportional(12.), tone().ink);
            let x = if i == 0 {
                area.left() + 14.
            } else {
                area.right() - galley.size().x
            };
            p.circle(
                pos2(x - 10., area.top() - 17.),
                5.,
                Color32::TRANSPARENT,
                (3., *color),
            );
            p.galley(
                pos2(x, area.top() - 17. - galley.size().y / 2.),
                galley,
                tone().ink,
            );
        }
        let g = p.layout_no_wrap(
            "TEMPERATURE · °C".into(),
            FontId::proportional(11.),
            tone().soft,
        );
        let pos = pos2(outer.left(), area.center().y + g.size().x / 2.);
        p.add(epaint::TextShape::new(pos, g, tone().soft).with_angle(-std::f32::consts::FRAC_PI_2));
        if area.width() < 80. || area.height() < 50. {
            return;
        }
        let dates = lines.iter().flat_map(|l| l.2.iter().map(|v| v.0));
        let Some(start) = dates.clone().min() else {
            return;
        };
        let days = (dates.max().unwrap() - start).num_days() as f32;
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for t in lines.iter().flat_map(|l| l.2.iter().filter_map(|v| v.1)) {
            min = min.min(t as f32);
            max = max.max(t as f32);
        }
        if !min.is_finite() {
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                "No overlapping readings",
                FontId::proportional(17.),
                tone().soft,
            );
            return;
        }
        let pad = ((max - min) * 0.1).max(1.);
        min = (min - pad).floor();
        max = (max + pad).ceil();
        let full = days.max(1.);
        self.timeline.update(ui.ctx());
        let pointer = self.timeline.interact(ui, &response, area, 1. / full);
        let left = self.timeline.view.left * full;
        let span = self.timeline.view.span * full;
        let x = |day: f32| {
            if days == 0. {
                area.center().x
            } else {
                area.left() + (day - left) * area.width() / span
            }
        };
        let y = |t: f32| area.bottom() - (t - min) * area.height() / (max - min);
        for k in 1..16 {
            let row = area.top() + area.height() * k as f32 / 16.;
            let alpha = if k % 4 == 0 { 37 } else { 16 };
            p.hline(grid_range(area, row), row, (1., white(alpha)));
        }
        for i in 0..=4 {
            let t = min + (max - min) * i as f32 / 4.;
            p.text(
                pos2(area.left() - 9., y(t)),
                Align2::RIGHT_CENTER,
                format!("{t:.1}"),
                FontId::monospace(11.),
                tone().soft,
            );
        }
        if min < 0. && max > 0. {
            p.hline(
                grid_range(area, y(0.)),
                y(0.),
                Stroke::new(1_f32, white(42)),
            );
        }
        let ticks = (area.width() / 103.).floor().max(1.);
        let step = (span / ticks).round().max(1.) as usize;
        for d in (left.ceil() as usize..=(left + span).min(days) as usize).step_by(step) {
            let mut date = start + Days::new(d as u64);
            if self.mode == Mode::Monthly
                && span > 100.
                && let Some((actual, _)) = lines[0]
                    .2
                    .iter()
                    .min_by_key(|(dt, _)| (*dt - date).num_days().abs())
            {
                date = *actual;
            }
            p.text(
                pos2(x(d as f32).min(outer.right() - 36.), area.bottom() + 12.),
                Align2::CENTER_TOP,
                date.format("%d.%m.%Y"),
                FontId::monospace(11.),
                tone().soft,
            );
        }
        let mut clip = area;
        clip.max.x = clip.left() + clip.width() * reveal;
        let plot = p.with_clip_rect(clip);
        let hover = pointer.filter(|pos| clip.contains(*pos));
        let mut closest = 24.;
        let mut hint = String::new();
        for (name, color, points) in &lines {
            let smooth = points.len() <= 60 && span / full > 0.1;
            let mut segment = Vec::new();
            let mut previous = None;
            for &(date, value) in *points {
                let Some(t) = value else {
                    if smooth {
                        if segment.len() == 1 {
                            plot.circle_filled(segment[0], 3., *color);
                        } else {
                            curve(&plot, &segment, *color);
                        }
                        segment.clear();
                    }
                    previous = None;
                    continue;
                };
                let pos = pos2(x((date - start).num_days() as f32), y(t as f32));
                if smooth {
                    segment.push(pos);
                } else if let Some(prev) = previous {
                    plot.line_segment([prev, pos], Stroke::new(2.3_f32, *color));
                }
                previous = Some(pos);
                if !area.expand(1.).contains(pos) {
                    continue;
                }
                if !smooth || points.len() == 1 || hover.is_some_and(|h| h.distance(pos) < 6.) {
                    plot.circle_filled(pos, if smooth { 3. } else { 1.4 }, *color);
                }
                if let Some(cursor) = hover {
                    let dist = cursor.distance(pos);
                    if dist < closest {
                        closest = dist;
                        hint = format!("{name}   {}    {t:.2} °C", date.format("%d.%m.%Y"));
                    }
                }
            }
            if smooth {
                if segment.len() == 1 {
                    plot.circle_filled(segment[0], 3., *color);
                } else {
                    curve(&plot, &segment, *color);
                }
            }
        }
        if !hint.is_empty() {
            crate::data_tip(ui, &hint);
        }
    }
}
