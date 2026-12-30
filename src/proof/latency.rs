//! A proof-only press-to-render test. Measure the thumb from actual GL pixels
//! after all layers have painted, without reading the entire window.
use super::*;
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::{
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

pub fn latency_mode() -> bool {
    static ENABLED: LazyLock<bool> =
        LazyLock::new(|| std::env::args().any(|a| a == "--latency-proof"));
    *ENABLED
}

#[derive(Default)]
struct Run {
    since: Option<Instant>,
    down: Option<Instant>,
    up: Option<Instant>,
    moved: Option<Instant>,
    initial: Option<f32>,
    n: usize,
    log: String,
}
static RUN: LazyLock<Mutex<Run>> = LazyLock::new(Default::default);

pub fn inject_click(ctx: &Context, input: &mut RawInput) {
    input.system_theme = Some(Theme::Dark);
    let mut run = RUN.lock().unwrap();
    let now = Instant::now();
    let age = run.since.get_or_insert(now).elapsed();
    if age < Duration::from_millis(240) {
        return;
    }
    let offset = window::offset(ctx);
    let size = ctx.screen_rect().size() - offset;
    let switch = run.n % 2 == 0;
    let manual = [0, 1, SUNRISE][run.n / 2 % 3];
    let pos = if switch {
        atlas::appearance::switch_center(size)
    } else {
        atlas::appearance::card_rect(size, manual).center()
    } + offset;
    input.events.push(Event::PointerMoved(pos));
    let mut button = |pressed| {
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        })
    };
    if age >= Duration::from_millis(400) && run.down.is_none() {
        run.down = Some(Instant::now());
        button(true);
    } else if let Some(down) = run.down {
        if run.up.is_none() && down.elapsed() >= Duration::from_millis(80) {
            run.up = Some(Instant::now());
            button(false);
        }
        if down.elapsed() > Duration::from_millis(830) {
            let held = run.up.unwrap().duration_since(down).as_secs_f64() * 1000.;
            let latency = run
                .moved
                .map_or(-1., |t| t.duration_since(down).as_secs_f64() * 1000.);
            let mode = if switch { "system" } else { "manual" };
            run.log
                .push_str(&format!("{mode} {held:.2} {latency:.2}\n"));
            run.n += 1;
            run.since = Some(now);
            run.down = None;
            run.up = None;
            run.moved = None;
            run.initial = None;
            if run.n == 12 {
                std::fs::write("latency-proof.log", &run.log).unwrap();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

pub fn sample_switch(ctx: &Context) {
    let offset = window::offset(ctx);
    let pos = atlas::appearance::switch_center(ctx.screen_rect().size() - offset) + offset;
    let layer = ctx.layer_painter(LayerId::new(Order::Debug, Id::new("atlas palette")));
    let callback = CallbackFn::new(move |info, painter| {
        let mut run = RUN.lock().unwrap();
        if run.moved.is_some()
            || run
                .since
                .is_none_or(|t| t.elapsed() < Duration::from_millis(320))
        {
            return;
        }
        let scale = info.pixels_per_point;
        let half = (18. * scale).round() as i32;
        let x = (pos.x * scale).round() as i32 - half;
        let y = info.screen_size_px[1] as i32 - (pos.y * scale).round() as i32;
        if x < 0
            || y < 0
            || y >= info.screen_size_px[1] as i32
            || x + 2 * half > info.screen_size_px[0] as i32
        {
            return;
        }
        let mut rgba = vec![0u8; 8 * half as usize];
        // SAFETY: callback runs on the active GL context. One RGBA8 row,
        // four bytes per pixel, with the bounds checked above.
        unsafe {
            painter.gl().read_pixels(
                x,
                y,
                2 * half,
                1,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut rgba)),
            );
        }
        let rendered = Instant::now();
        // The two strongest edges across the track belong to the thumb.
        let mut moment = 0.;
        let mut weight = 0.;
        for (i, pair) in rgba.windows(8).step_by(4).enumerate() {
            let contrast = (0..3)
                .map(|k| pair[k].abs_diff(pair[k + 4]) as f32)
                .sum::<f32>();
            if contrast > 12. {
                moment += contrast * (i as f32 + 1. - half as f32);
                weight += contrast;
            }
        }
        if weight < 30. {
            return;
        }
        let center = moment / weight / scale;
        if run.down.is_none() {
            run.initial = Some(center);
        } else if let Some(start) = run.initial {
            let direction = if run.n % 2 == 0 { 1. } else { -1. };
            if start * direction < -6. && (center - start) * direction >= 0.8 {
                run.moved = Some(rendered);
            }
        }
    });
    layer.add(PaintCallback {
        rect: ctx.screen_rect(),
        callback: Arc::new(callback),
    });
}
