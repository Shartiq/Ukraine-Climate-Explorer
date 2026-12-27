//! Timed groups in the existing paint layer. Layout, picking and map projection
//! stay fixed. Each new group closes the preceding range, including on early exit.
use super::*;
use eframe::egui::layers::ShapeIdx;

fn ease(elapsed: f32, delay: f32, duration: f32) -> f32 {
    let t = ((elapsed - delay) / duration).clamp(0., 1.);
    1. - (1. - t).powi(3)
}

struct Group {
    start: ShapeIdx,
    progress: f32,
    offset: Vec2,
    scale_from: f32,
}

pub(super) struct Motion<'p> {
    p: &'p Painter,
    page: f32,
    data: f32,
    current: Option<Group>,
    child: Option<Group>,
    elapsed: f32,
}

impl<'p> Motion<'p> {
    pub fn new(state: &State, p: &'p Painter) -> Self {
        let now = p.ctx().input(|i| i.time);
        Self {
            p,
            page: ((now - state.entered) * 1000.) as f32,
            data: ((now - state.data_entered) * 1000.) as f32,
            current: None,
            child: None,
            elapsed: 0.,
        }
    }
    pub fn panel(&mut self, delay: f32, offset: Vec2) {
        self.begin(self.page - delay * 1.35, offset, 0.965);
    }
    pub fn result(&mut self, delay: f32, offset: Vec2) {
        self.begin(
            (self.page - delay * 1.35).min(self.data - delay * 0.65),
            offset,
            0.946,
        );
    }
    // Child ranges are local to a panel. Finish them first so they inherit
    // the parent's scale as well as their own short entrance.
    pub fn item(&mut self, delay: f32) {
        self.finish_item();
        self.child = self.group(ease(self.elapsed, delay, 460.), Vec2::ZERO, 0.92);
    }
    pub fn finish_item(&mut self) {
        if let Some(g) = self.child.take() {
            self.apply(g);
        }
    }
    /// Restart only the content whose filters changed.
    fn elapsed(&self, id: &'static str, key: impl std::hash::Hash) -> f32 {
        let ctx = self.p.ctx();
        let now = ctx.input(|i| i.time);
        let key = Id::new(key);
        let elapsed = ctx.data_mut(|d| {
            let prev = d.get_temp_mut_or_insert_with(Id::new(id), || (key, now - 10.));
            if prev.0 != key {
                *prev = (key, now);
            }
            (now - prev.1) * 1000.
        });
        self.data.min(elapsed as f32)
    }
    pub fn refresh(&mut self, id: &'static str, key: impl std::hash::Hash) {
        self.data = self.elapsed(id, key);
    }

    pub fn trace(&self, delay: f32) -> f32 {
        self.draw(delay, self.data, 790.)
    }
    pub fn trend(&self, delay: f32) -> f32 {
        self.draw(delay, self.data, 1550.)
    }
    pub fn series(&self, delay: f32, id: &'static str, key: impl std::hash::Hash) -> f32 {
        self.draw(delay, self.elapsed(id, key), 790.)
    }
    fn draw(&self, delay: f32, data: f32, duration: f32) -> f32 {
        let elapsed = (self.page - delay * 1.35).min(data - delay * 0.65);
        let t = (elapsed / duration).clamp(0., 1.);
        if t < 1. {
            self.p.ctx().request_repaint();
        }
        t * t * (3. - 2. * t)
    }
    fn begin(&mut self, elapsed: f32, offset: Vec2, scale_from: f32) {
        self.finish();
        self.elapsed = elapsed;
        self.current = self.group(ease(elapsed, 0., 590.), offset * 0.22, scale_from);
    }
    fn group(&self, progress: f32, offset: Vec2, scale_from: f32) -> Option<Group> {
        if progress >= 1. {
            return None;
        }
        let ctx = self.p.ctx();
        ctx.request_repaint();
        let start = ctx.graphics_mut(|g| g.entry(self.p.layer_id()).next_idx());
        Some(Group {
            start,
            progress,
            offset,
            scale_from,
        })
    }
    pub fn finish(&mut self) {
        self.finish_item();
        if let Some(group) = self.current.take() {
            self.apply(group);
        }
    }
    fn apply(&self, group: Group) {
        let Group {
            start,
            progress,
            offset,
            scale_from,
        } = group;
        self.p.ctx().graphics_mut(|g| {
            let list = g.entry(self.p.layer_id());
            let end = list.next_idx();
            if start.0 == end.0 {
                return;
            }
            if progress <= 0. {
                for i in start.0..end.0 {
                    list.reset_shape(ShapeIdx(i));
                }
                return;
            }
            let bounds = list
                .all_entries()
                .skip(start.0)
                .fold(Rect::NOTHING, |rect, s| {
                    let visible = s.shape.visual_bounding_rect().intersect(s.clip_rect);
                    if visible.is_positive() {
                        rect.union(visible)
                    } else {
                        rect
                    }
                });
            if !bounds.is_finite() {
                return;
            }
            let scaling = scale_from + (1. - scale_from) * progress;
            // Zoom around this group's center, independently of viewport size.
            let translation = bounds.center().to_vec2() * (1. - scaling) + offset * (1. - progress);
            list.transform_range(
                start,
                end,
                emath::TSTransform {
                    scaling,
                    translation,
                },
            );
            for i in start.0..end.0 {
                list.mutate_shape(ShapeIdx(i), |s| {
                    if let Shape::Text(t) = &mut s.shape {
                        t.opacity_factor *= progress;
                    } else {
                        epaint::shape_transform::adjust_colors(&mut s.shape, move |color| {
                            if *color != Color32::PLACEHOLDER {
                                *color = color.gamma_multiply(progress);
                            }
                        });
                    }
                });
            }
        });
    }
}
impl Drop for Motion<'_> {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_have_distinct_starts_and_settle_exactly() {
        assert_eq!(ease(80., 105., 590.), 0.);
        assert!(ease(80., 0., 590.) > 0.3);
        assert_eq!(ease(900., 260., 590.), 1.);
        let mut last = 0.;
        for ms in 0..800 {
            let v = ease(ms as f32, 120., 590.);
            assert!(v >= last && v <= 1.);
            last = v;
        }
    }

    #[test]
    fn paint_ranges_fade_independently_and_leave_navigation_fixed() {
        let ctx = Context::default();
        let _ = ctx.run(RawInput::default(), |ctx| {
            let layer = LayerId::new(Order::Middle, Id::new("test-blocks"));
            let p = ctx.layer_painter(layer);
            let at = pos2(100., 75.);
            let nav = p.circle_filled(at, 5., GOLD);
            let mut fx = Motion {
                p: &p,
                page: 120.,
                data: 1000.,
                current: None,
                child: None,
                elapsed: 0.,
            };
            fx.panel(0., vec2(0., 12.));
            let early = p.circle_filled(at, 5., GOLD);
            fx.result(70., vec2(0., 12.));
            let late = p.circle_filled(at, 5., GOLD);
            fx.panel(170., Vec2::ZERO);
            let pending = p.circle_filled(at, 5., GOLD);
            drop(fx);
            ctx.graphics(|g| {
                let mut shapes = g.get(layer).unwrap().all_entries();
                let sample = |idx: ShapeIdx| {
                    let item = g.get(layer).unwrap().all_entries().nth(idx.0).unwrap();
                    let Shape::Circle(dot) = &item.shape else {
                        panic!("expected a circle")
                    };
                    (dot.center, dot.fill.a())
                };
                assert_eq!(sample(nav), (at, 255));
                assert!(sample(early).0.y > at.y && sample(early).0.y < sample(late).0.y);
                assert!(sample(early).1 > sample(late).1);
                assert!(matches!(shapes.nth(pending.0).unwrap().shape, Shape::Noop));
            });
        });
    }

    #[test]
    fn children_scale_inside_their_panel_and_trends_draw_slowly() {
        let ctx = Context::default();
        let _ = ctx.run(RawInput::default(), |ctx| {
            let layer = LayerId::new(Order::Middle, Id::new("scale-test"));
            let p = ctx.layer_painter(layer);
            let mut fx = Motion {
                p: &p,
                page: 225.,
                data: 10000.,
                current: None,
                child: None,
                elapsed: 0.,
            };
            let at = pos2(200., 200.);
            fx.panel(0., Vec2::ZERO);
            let outer = p.circle_filled(at, 50., GOLD);
            fx.item(150.);
            let inner = p.circle_filled(at, 20., GOLD);
            fx.finish();
            ctx.graphics(|g| {
                let radius = |id: ShapeIdx| {
                    let entry = g.get(layer).unwrap().all_entries().nth(id.0).unwrap();
                    let Shape::Circle(c) = &entry.shape else {
                        panic!("missing scale")
                    };
                    assert!(c.center.distance(at) < 0.01);
                    c.radius
                };
                assert!((47.5..50.).contains(&radius(outer)));
                assert!(radius(inner) / 20. < radius(outer) / 50.);
            });
            fx.page = 775.;
            assert!((fx.trend(0.) - 0.5).abs() < 0.001);
            assert!(fx.trace(0.) > 0.99);
            fx.page = 2100.;
            assert_eq!(fx.trend(311.), 1.);
        });
    }
}
