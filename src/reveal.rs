//! Keep the previous frame on the GPU while the new palette is revealed.
//! The capture runs after the old overlay so rapid changes continue from
//! exactly what was on screen, without a CPU screenshot or texture upload.
use super::*;
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct Reveal {
    pending: Option<Capture>,
    active: Option<Overlay>,
}

struct Capture {
    target: usize,
    requested: f64,
    ready: Arc<AtomicBool>,
    frame: TextureHandle,
    screen: Rect,
    center: Pos2,
}

struct Overlay {
    old: TextureHandle,
    screen: Rect,
    center: Pos2,
    started: f64,
}

const DURATION: f64 = 0.44;
pub(super) fn painter(ctx: &Context) -> Painter {
    ctx.layer_painter(LayerId::new(Order::Debug, Id::new("atlas palette")))
}
impl Reveal {
    pub fn target(&self) -> usize {
        self.pending.as_ref().map_or_else(palette, |v| v.target)
    }

    pub fn update(
        &mut self,
        ctx: &Context,
        next: Option<usize>,
        origin: Option<Pos2>,
    ) -> Option<usize> {
        let now = ctx.input(|i| i.time);
        if interface::options().reduced {
            self.active = None;
            let pending = self.pending.take().map(|v| v.target);
            return next.or(pending).filter(|&index| index != palette());
        }
        let screen = ctx.screen_rect();
        if let Some(index) = next {
            let center = origin.unwrap_or_else(|| pos2(48., screen.bottom() - 70.));
            if index == palette() {
                self.pending = None;
            } else if let Some(pending) = &mut self.pending {
                pending.target = index;
                pending.center = center;
            } else {
                // egui owns and frees the texture. The render callback replaces
                // its single placeholder texel with the actual framebuffer.
                let frame = ctx.load_texture(
                    "atlas palette",
                    ColorImage::new([1, 1], Color32::TRANSPARENT),
                    TextureOptions::LINEAR,
                );
                self.pending = Some(Capture {
                    target: index,
                    requested: now,
                    ready: Default::default(),
                    frame,
                    screen,
                    center,
                });
            }
        }
        let pending = self.pending.as_ref()?;
        let ready = pending.ready.load(Ordering::Acquire);
        if !ready && screen == pending.screen && now - pending.requested < 0.2 {
            ctx.request_repaint();
            return None;
        }
        let pending = self.pending.take().unwrap();
        self.active = (ready && screen == pending.screen).then(|| Overlay {
            old: pending.frame,
            screen,
            center: pending.center,
            started: pending.requested,
        });
        Some(pending.target)
    }

    pub fn paint(&mut self, ctx: &Context) {
        let painter = painter(ctx);
        if self.active.is_some() {
            self.paint_overlay(ctx, &painter);
        }
        let Some(capture) = &self.pending else {
            return;
        };
        let ready = capture.ready.clone();
        let id = capture.frame.id();
        let callback = CallbackFn::new(move |info, painter| {
            let [w, h] = info.screen_size_px;
            if w == 0 || h == 0 || w.max(h) as usize > painter.max_texture_side() {
                return;
            }

            let Some(texture) = painter.texture(id) else {
                return;
            };
            let gl = painter.gl();
            // Match egui_glow's sampling shader, which re-encodes sRGB
            // textures after the GPU converts them to linear values.
            let srgb = (gl.version().is_embedded && gl.version().major >= 3)
                || gl
                    .supported_extensions()
                    .iter()
                    .any(|ext| ext.contains("sRGB"));
            let format = if srgb {
                glow::SRGB8_ALPHA8
            } else {
                glow::RGBA8
            };
            // SAFETY: egui_glow invokes this with its own GL context current.
            // Only our live texture is modified, within the framebuffer
            // bounds. The painter restores its state after this callback.
            unsafe {
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, format, 0, 0, w as i32, h as i32, 0);
                gl.bind_texture(glow::TEXTURE_2D, None);
            }
            ready.store(true, Ordering::Release);
        });
        painter.add(PaintCallback {
            rect: ctx.screen_rect(),
            callback: Arc::new(callback),
        });
    }

    fn paint_overlay(&mut self, ctx: &Context, painter: &Painter) {
        let Some(overlay) = &self.active else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let duration = DURATION / interface::speed() as f64;
        let b = overlay.screen;
        if b != ctx.screen_rect() || now - overlay.started >= duration {
            self.active = None;
            return;
        }
        ctx.request_repaint();
        let t = ((now - overlay.started) / duration).clamp(0., 1.) as f32;
        let eased = 1. - (1. - t).powi(2);
        let center = overlay.center;
        let far = (center - b.min).max(b.max - center).length();
        let radius = (far + 48.) * eased;
        let mut mesh = Mesh::with_texture(overlay.old.id());
        // A feathered inner edge, then opaque triangles beyond the viewport.
        const SEGMENTS: u32 = 144;
        for i in 0..SEGMENTS {
            let ray = Vec2::angled(std::f32::consts::TAU * i as f32 / SEGMENTS as f32);
            for (d, color) in [
                ((radius - 44.).max(0.), Color32::TRANSPARENT),
                (radius, Color32::WHITE),
                (far + 64., Color32::WHITE),
            ] {
                let pos = center + ray * d;
                // The GL framebuffer starts at the bottom left.
                let xy = (pos - b.min) / b.size();
                let uv = pos2(xy.x, 1. - xy.y);
                mesh.vertices.push(epaint::Vertex { pos, uv, color });
            }
            for j in 0..2 {
                let a = 3 * i + j;
                let z = 3 * ((i + 1) % SEGMENTS) + j;
                mesh.add_triangle(a, a + 1, z);
                mesh.add_triangle(z, a + 1, z + 1);
            }
        }
        painter.add(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_is_used_next_frame_and_dropped_on_resize() {
        let ctx = Context::default();
        activate(2, &ctx);
        let mut reveal = Reveal::default();
        let point = pos2(1192., 119.);
        let mut draw = |time, width, next| {
            let mut result = None;
            let output = ctx.run(
                RawInput {
                    time: Some(time),
                    screen_rect: Some(r(0., 0., width, 900.)),
                    ..Default::default()
                },
                |ctx| {
                    result = reveal.update(ctx, next, Some(point));
                    reveal.paint(ctx);
                },
            );
            if let Some(pending) = &reveal.pending {
                assert!(
                    output
                        .shapes
                        .iter()
                        .any(|s| matches!(s.shape, Shape::Callback(_)))
                );
                pending.ready.store(true, Ordering::Release);
            }
            (result, reveal.active.as_ref().map(|layer| layer.center))
        };
        assert_eq!(draw(0., 1440., Some(1)), (None, None));
        assert_eq!(draw(0.016, 1440., None), (Some(1), Some(point)));
        assert_eq!(draw(0.032, 1500., None), (None, None));
    }
    #[test]
    fn latest_palette_wins_and_times_out_without_a_renderer() {
        let ctx = Context::default();
        activate(2, &ctx);
        let mut reveal = Reveal::default();
        for (time, next, result) in [
            (0., Some(0), None),
            (0.05, Some(1), None),
            (0.3, None, Some(1)),
            (0.4, None, None),
        ] {
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    assert_eq!(reveal.update(ctx, next, None), result);
                    reveal.paint(ctx);
                },
            );
        }
        assert!(reveal.active.is_none() && reveal.pending.is_none());
    }
}
