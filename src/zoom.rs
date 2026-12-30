//! Interruptible zoom shared by the map and the time axes.
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(super) struct Glide<T> {
    pub from: T,
    pub to: T,
    ratio: f32,
    start: f64,
    duration: f64,
    wheel: bool,
}
impl<T> Glide<T> {
    pub fn new(ctx: &Context, from: T, to: T, ratio: f32, wheel: bool) -> Self {
        ctx.request_repaint();
        Self {
            from,
            to,
            ratio,
            start: ctx.input(|i| i.time),
            duration: if wheel {
                0.29
            } else {
                0.39 + 0.046 * ratio.log2().abs().min(12.) as f64
            },
            wheel,
        }
    }

    // Interpolate at constant relative scale. Mixing position with the same
    // fraction keeps the point under the pointer fixed throughout the glide.
    pub fn fraction(self, ctx: &Context) -> f32 {
        if crate::interface::options().reduced {
            return 1.;
        }
        let ratio = self.ratio;
        let t = ((ctx.input(|i| i.time) - self.start) * crate::interface::speed() as f64
            / self.duration)
            .clamp(0., 1.) as f32;
        if t >= 1. {
            return 1.;
        }
        ctx.request_repaint();
        let eased = if self.wheel {
            1. - (1. - t).powi(3)
        } else {
            t * t * (3. - 2. * t)
        };
        if (ratio - 1.).abs() < 0.001 {
            eased
        } else {
            ((ratio.powf(eased) - 1.) / (ratio - 1.)).clamp(0., 1.)
        }
    }
}

// Rapid input accumulates, but reversing the wheel interrupts the old direction immediately.
pub(super) fn next_span(current: f32, target: f32, factor: f32, minimum: f32, wheel: bool) -> f32 {
    let reverse = (target - current) * (factor - 1.) > 0.;
    let span = if wheel && reverse { current } else { target };
    (span / factor).clamp(minimum, 1.)
}

pub(super) fn wheel_factor(ui: &Ui) -> Option<f32> {
    // Use the actual gesture once, not an egui smoothing tail at a new pointer position.
    let dy = ui.input_mut(|i| {
        i.smooth_scroll_delta.y = 0.;
        i.raw_scroll_delta.y
    });
    (dy.abs() > 0.01).then(|| (dy * 0.006).clamp(-2., 2.).exp())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Axis {
    pub left: f32,
    pub span: f32,
}
impl Default for Axis {
    fn default() -> Self {
        Self { left: 0., span: 1. }
    }
}
impl Axis {
    fn shift(self, amount: f32) -> Self {
        Self {
            left: (self.left + amount).clamp(0., 1. - self.span),
            ..self
        }
    }
    fn scale(self, span: f32, anchor: f32) -> Self {
        Self { span, ..self }.shift((self.span - span) * anchor)
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Timeline {
    pub view: Axis,
    glide: Option<Glide<Axis>>,
}
impl Timeline {
    pub fn update(&mut self, ctx: &Context) {
        if let Some(g) = self.glide {
            let t = g.fraction(ctx);
            if t >= 1. {
                self.view = g.to;
                self.glide = None;
            } else {
                self.view = Axis {
                    left: lerp(g.from.left..=g.to.left, t),
                    span: lerp(g.from.span..=g.to.span, t),
                };
            }
        }
    }
    fn animate(&mut self, ctx: &Context, to: Axis, wheel: bool) {
        if self.glide.map_or(self.view, |g| g.to) == to {
            return;
        }
        if crate::interface::options().reduced {
            self.view = to;
            self.glide = None;
            ctx.request_repaint();
            return;
        }
        self.glide = Some(Glide::new(
            ctx,
            self.view,
            to,
            to.span / self.view.span,
            wheel,
        ));
    }
    pub fn reset(&mut self, ctx: &Context) {
        self.animate(ctx, Axis::default(), false);
    }
    pub fn scale(&mut self, ctx: &Context, factor: f32, minimum: f32, anchor: f32, wheel: bool) {
        let span = self.glide.map_or(self.view, |g| g.to).span;
        let next = next_span(self.view.span, span, factor, minimum, wheel);
        if next != span {
            self.animate(ctx, self.view.scale(next, anchor), wheel);
        }
    }
    pub fn interact(
        &mut self,
        ui: &Ui,
        response: &Response,
        area: Rect,
        minimum: f32,
    ) -> Option<Pos2> {
        if !ui.is_enabled() {
            return None;
        }
        if response.dragged_by(PointerButton::Primary) {
            self.glide = None;
            self.view = self
                .view
                .shift(-response.drag_delta().x * self.view.span / area.width());
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            return None;
        }
        let pos = response.hover_pos().filter(|p| area.contains(*p))?;
        if response.double_clicked() {
            self.reset(ui.ctx());
        } else if let Some(factor) = wheel_factor(ui) {
            self.scale(
                ui.ctx(),
                factor,
                minimum,
                (pos.x - area.left()) / area.width(),
                true,
            );
        }
        if self.view.span < 1. {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        Some(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline_clamps_both_ends_and_interrupts_without_a_jump() {
        let ctx = Context::default();
        let mut timeline = Timeline::default();
        let tick = |axis: &mut Timeline, time| {
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| axis.update(ctx),
            );
        };
        tick(&mut timeline, 0.);
        timeline.scale(&ctx, 1.5, 1., 0.5, false);
        assert!(timeline.glide.is_none());
        timeline.scale(&ctx, 50., 0.1, 0., true);
        tick(&mut timeline, 0.4);
        assert_eq!(
            timeline.view,
            Axis {
                left: 0.,
                span: 0.1
            }
        );
        timeline.view = timeline.view.shift(10.);
        assert_eq!(timeline.view.left, 0.9);
        timeline.reset(&ctx);
        tick(&mut timeline, 0.6);
        let mid = timeline.view;
        assert!(mid.span > 0.1 && mid.span < 1.);
        timeline.scale(&ctx, 2., 0.1, 0.5, true);
        assert_eq!(timeline.view, mid);
        tick(&mut timeline, 1.);
        assert!((timeline.view.span - (mid.span / 2.).max(0.1)).abs() < 0.00001);
        assert!(
            (timeline.view.left + timeline.view.span * 0.5 - mid.left - mid.span * 0.5).abs()
                < 0.00001
        );
        assert_eq!(timeline.view.shift(-10.).left, 0.);
    }
}
