//! Window controls use logical desktop pixels, independent of the dashboard zoom.
use super::*;
use eframe::egui::viewport::ResizeDirection;

pub(super) const HEIGHT: f32 = 42.;
const TITLE: &str = "Ukraine Climate Explorer  ·  Atlas";

pub(super) fn viewport() -> ViewportBuilder {
    #[cfg(windows)]
    let icon = {
        let (index, _) = atlas::startup_palette(None);
        let image = brand::taskbar::bitmap(THEMES[index]);
        IconData {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        }
    };
    #[cfg(not(windows))]
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/uce.png"))
        .expect("Invalid UCE icon");
    ViewportBuilder::default()
        .with_icon(icon)
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size([1440., 900. + HEIGHT])
        .with_min_inner_size([890., 620.])
}

pub(super) fn offset(ctx: &Context) -> Vec2 {
    if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        Vec2::ZERO
    } else {
        vec2(0., HEIGHT / ctx.zoom_factor())
    }
}

fn restored(ctx: &Context) -> bool {
    ctx.input(|i| {
        !i.viewport().maximized.unwrap_or(false) && !i.viewport().fullscreen.unwrap_or(false)
    })
}

#[cfg(windows)]
pub(super) fn native_corners(ctx: &Context, frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    let rounded = restored(ctx);
    let id = Id::new("native-window-corners");
    if ctx.data(|d| d.get_temp::<bool>(id)) == Some(rounded) {
        return;
    }
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let preference = if rounded {
        DWMWCP_ROUND
    } else {
        DWMWCP_DONOTROUND
    };
    // DWM clips the actual window, including the map. Paint a single stroke ourselves.
    for (attr, value) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, preference as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        // SAFETY: the frame owns this live HWND. DWM reads a 32-bit value synchronously.
        unsafe {
            DwmSetWindowAttribute(
                window.hwnd.get() as _,
                attr as u32,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of_val(&value) as u32,
            );
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, rounded));
}

fn outline(ctx: &Context) {
    if !restored(ctx) {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("window-outline")));
    let radius = (8. / ctx.zoom_factor()).round() as u8;
    let width = 1. / ctx.pixels_per_point();
    painter.rect_stroke(
        ctx.screen_rect(),
        radius,
        (width, white(44)),
        StrokeKind::Inside,
    );
}

pub(super) fn edge_width(ctx: &Context) -> f32 {
    if !restored(ctx) {
        0.
    } else {
        5. / ctx.zoom_factor()
    }
}

fn edge(screen: Rect, pt: Pos2, width: f32) -> Option<(ResizeDirection, CursorIcon)> {
    use ResizeDirection::*;
    if width <= 0. || !screen.contains(pt) {
        return None;
    }
    let x = (pt.x - screen.left()).min(screen.right() - pt.x);
    let y = (pt.y - screen.top()).min(screen.bottom() - pt.y);
    if x.min(y) > width {
        return None;
    }
    let left = pt.x < screen.center().x;
    let top = pt.y < screen.center().y;
    Some(if x.max(y) <= width * 2. {
        match (left, top) {
            (true, true) => (NorthWest, CursorIcon::ResizeNwSe),
            (false, false) => (SouthEast, CursorIcon::ResizeNwSe),
            (false, true) => (NorthEast, CursorIcon::ResizeNeSw),
            (true, false) => (SouthWest, CursorIcon::ResizeNeSw),
        }
    } else if x < y {
        (if left { West } else { East }, CursorIcon::ResizeHorizontal)
    } else {
        (if top { North } else { South }, CursorIcon::ResizeVertical)
    })
}

pub(super) fn show(ctx: &Context, offset: Vec2) {
    if offset.y <= 0. {
        return;
    }
    let screen = ctx.screen_rect();
    let unit = 1. / ctx.zoom_factor();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let bar = Rect::from_min_size(screen.min, vec2(screen.width(), offset.y));
    let edge_width = edge_width(ctx);
    let id = Id::new("title-bar");
    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(bar.min)
        .default_size(bar.size())
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_min_size(bar.size());
            let p = ui.painter();
            p.rect_filled(bar, 0, tone().paper);
            p.hline(bar.x_range(), bar.bottom() - 0.5 * unit, (unit, white(22)));
            p.text(
                bar.left_center() + vec2(16., -0.5) * unit,
                Align2::LEFT_CENTER,
                TITLE,
                FontId::new(14. * unit, FontFamily::Name("bold".into())),
                tone().ink,
            );
            let pill = Rect::from_center_size(
                bar.right_center() - vec2(59., 0.) * unit,
                vec2(98., 28.) * unit,
            );
            let drag = Rect::from_min_max(
                bar.min + Vec2::splat(edge_width),
                pos2(pill.left() - unit * 5., bar.bottom()),
            );
            let handle = ui.interact(drag, id.with("drag"), Sense::click_and_drag());
            if handle.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            } else if handle.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            p.rect(
                pill,
                (14. * unit).round() as u8,
                white(16),
                (unit, white(31)),
                StrokeKind::Inside,
            );
            p.hline(
                (pill.left() + 14. * unit)..=(pill.right() - 14. * unit),
                pill.top() + unit,
                (unit, white(12)),
            );
            for i in 0..3 {
                let center = pill.center() + vec2((i as f32 - 1.) * 32., 0.) * unit;
                let b = Rect::from_center_size(center, vec2(32., 28.) * unit);
                let response = ui
                    .interact(b, id.with(i), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let hover = ctx.animate_bool_with_time(
                    response.id.with("over"),
                    response.hovered() || response.has_focus(),
                    crate::interface::duration(0.15),
                );
                let press = ctx.animate_bool_with_time(
                    response.id.with("down"),
                    response.is_pointer_button_down_on(),
                    crate::interface::duration(0.09),
                );
                let tint = if i == 2 {
                    Color32::from_rgb(235, 67, 83)
                } else {
                    Color32::WHITE
                };
                let fill = if i == 2 { 0.86 } else { 0.13 };
                p.rect_filled(
                    b.shrink((2. + press) * unit),
                    (12. * unit).round() as u8,
                    tint.gamma_multiply(fill * hover),
                );
                let ink = tone().mute.lerp_to_gamma(tone().ink, hover);
                let stroke = Stroke::new(1.4 * unit, ink);
                let at = |x, y| center + vec2(x, y) * unit * (1. - 0.12 * press);
                let line = |a, b| {
                    p.line_segment([a, b], stroke);
                };
                match i {
                    0 => line(at(-5., 0.), at(5., 0.)),
                    1 if maximized => {
                        let front = Rect::from_two_pos(at(-5., -3.), at(3., 5.));
                        p.rect_stroke(front, 1, stroke, StrokeKind::Middle);
                        p.add(Shape::line(
                            vec![
                                at(-3., -3.),
                                at(-3., -5.),
                                at(5., -5.),
                                at(5., 3.),
                                at(3., 3.),
                            ],
                            stroke,
                        ));
                    }
                    1 => {
                        p.rect_stroke(
                            Rect::from_two_pos(at(-4., -4.), at(4., 4.)),
                            2,
                            stroke,
                            StrokeKind::Middle,
                        );
                    }
                    _ => {
                        line(at(-4.3, -4.3), at(4.3, 4.3));
                        line(at(-4.3, 4.3), at(4.3, -4.3));
                    }
                }
                if response.clicked() {
                    ctx.send_viewport_cmd(match i {
                        0 => ViewportCommand::Minimized(true),
                        1 => ViewportCommand::Maximized(!maximized),
                        _ => ViewportCommand::Close,
                    });
                }
            }
        });
    outline(ctx);
    if let Some(pos) = ctx.pointer_hover_pos()
        && let Some((direction, cursor)) = edge(screen, pos, edge_width)
    {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

// Existing page interaction tests describe pointer locations relative to the dashboard.
#[cfg(test)]
pub(super) fn windowed(ctx: &Context, mut input: RawInput) -> RawInput {
    let dy = HEIGHT / ctx.zoom_factor();
    input.screen_rect.as_mut().unwrap().max.y += dy;
    for event in &mut input.events {
        if let Event::PointerMoved(pos) | Event::PointerButton { pos, .. } = event {
            pos.y += dy;
        }
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(
        ctx: &Context,
        maximized: bool,
        fullscreen: bool,
        events: Vec<Event>,
    ) -> Vec<ViewportCommand> {
        let mut input = RawInput {
            screen_rect: Some(r(0., 0., 1440., 942.)),
            events,
            ..Default::default()
        };
        let view = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        view.maximized = Some(maximized);
        view.fullscreen = Some(fullscreen);
        let output = ctx.run(input, |ctx| show(ctx, offset(ctx)));
        output.viewport_output[&ViewportId::ROOT].commands.clone()
    }
    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }
    fn click(ctx: &Context, x: f32, max: bool, full: bool) -> Vec<ViewportCommand> {
        let pos = pos2(x, 21.);
        frame(ctx, max, full, vec![Event::PointerMoved(pos)]);
        frame(ctx, max, full, vec![button(pos, true)]);
        frame(ctx, max, full, vec![button(pos, false)])
    }
    #[test]
    fn outline_follows_the_window_and_disappears_at_screen_edges() {
        let ctx = Context::default();
        for (width, height, zoom, maximized, full) in [
            (1440., 942., 1., false, false),
            (1900., 1060., 1.2, false, false),
            (960., 640., 0.66, false, false),
            (1920., 1080., 1., true, false),
            (1920., 1080., 1., false, true),
            (1440., 942., 1., false, false),
        ] {
            ctx.set_zoom_factor(zoom);
            let mut input = RawInput {
                screen_rect: Some(r(0., 0., width, height)),
                ..Default::default()
            };
            let vp = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
            vp.maximized = Some(maximized);
            vp.fullscreen = Some(full);
            let output = ctx.run(input, outline);
            if maximized || full {
                assert!(output.shapes.is_empty());
                continue;
            }
            let Shape::Rect(b) = &output.shapes[0].shape else {
                panic!("missing outline")
            };
            assert_eq!(b.rect, ctx.screen_rect());
            assert_eq!(b.stroke_kind, StrokeKind::Inside);
            assert!((b.stroke.width * ctx.pixels_per_point() - 1.).abs() < 0.01);
            assert!((b.corner_radius.nw as f32 * ctx.zoom_factor() - 8.).abs() < 0.75);
        }
    }
    #[test]
    fn controls_and_fullscreen() {
        let ctx = Context::default();
        fonts(&ctx);
        frame(&ctx, false, false, vec![]);
        assert!(click(&ctx, 1349., false, false).contains(&ViewportCommand::Minimized(true)));
        assert!(click(&ctx, 1381., false, false).contains(&ViewportCommand::Maximized(true)));
        assert!(click(&ctx, 1381., true, false).contains(&ViewportCommand::Maximized(false)));
        assert!(click(&ctx, 1413., false, false).contains(&ViewportCommand::Close));
        assert!(!click(&ctx, 1413., false, true).contains(&ViewportCommand::Close));
        assert_eq!(offset(&ctx), Vec2::ZERO);
    }
    #[test]
    fn dragging_double_click_and_resizing() {
        let ctx = Context::default();
        fonts(&ctx);
        frame(&ctx, false, false, vec![]);
        click(&ctx, 230., false, false);
        assert!(click(&ctx, 230., false, false).contains(&ViewportCommand::Maximized(true)));
        let point = pos2(400., 20.);
        frame(&ctx, false, false, vec![Event::PointerMoved(point)]);
        frame(&ctx, false, false, vec![button(point, true)]);
        assert!(
            frame(
                &ctx,
                false,
                false,
                vec![Event::PointerMoved(pos2(440., 36.))]
            )
            .contains(&ViewportCommand::StartDrag)
        );
        frame(&ctx, false, false, vec![button(point, false)]);
        let corner = pos2(1438., 941.);
        for maximized in [false, true] {
            let commands = frame(
                &ctx,
                maximized,
                false,
                vec![Event::PointerMoved(corner), button(corner, true)],
            );
            assert_eq!(
                commands.contains(&ViewportCommand::BeginResize(ResizeDirection::SouthEast)),
                !maximized
            );
            frame(&ctx, maximized, false, vec![button(corner, false)]);
        }
    }
}
