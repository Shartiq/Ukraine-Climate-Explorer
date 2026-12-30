//! Display preferences and scrollable workspace for enlarged fixed-size views.
use super::*;

pub const SCALES: [u16; 5] = [90, 100, 110, 125, 150];

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub scale: usize,
    pub font: usize,
    pub speed: u16,
    pub reduced: bool,
    pub tooltips: bool,
    pub density: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            scale: 1,
            font: 0,
            speed: 100,
            reduced: false,
            tooltips: true,
            density: 1,
        }
    }
}
impl Options {
    pub fn validate(&mut self) {
        if self.font >= FONT_NAMES.len() {
            self.font = 0;
        }
        if self.scale >= SCALES.len() {
            self.scale = 1;
        }
        if !(50..=200).contains(&self.speed) || !self.speed.is_multiple_of(10) {
            self.speed = 100;
        }
        if self.density > 2 {
            self.density = 1;
        }
    }
    pub fn factor(self) -> f32 {
        SCALES[self.scale] as f32 / 100.
    }
}
pub fn options() -> Options {
    locale::prefs().interface
}
pub fn density() -> f32 {
    options().density as f32 - 1.
}
pub fn speed() -> f32 {
    if options().reduced {
        1.
    } else {
        options().speed as f32 / 100.
    }
}
pub fn duration(seconds: f32) -> f32 {
    if options().reduced {
        seconds.min(0.085)
    } else {
        seconds / speed()
    }
}
pub fn travel(value: f32) -> f32 {
    if options().reduced { 0. } else { value }
}
pub fn origin(ctx: &Context) -> Vec2 {
    ctx.layer_transform_to_global(LayerId::background())
        .map_or_else(|| window::offset(ctx), |t| t.translation)
}

fn grab_id() -> Id {
    Id::new("workspace-grab")
}

pub fn grabbing(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Pos2>(grab_id()).is_some())
}

// Track global pointer positions so translating the content never feeds back into the drag.
fn grab_delta(ctx: &Context, viewport: Rect, enabled: bool) -> Option<Vec2> {
    let previous = ctx.data_mut(|d| d.remove_temp::<Pos2>(grab_id()));
    if !enabled {
        return None;
    }
    let (start, pos, held) = ctx.input(|i| {
        let pointer = &i.pointer;
        let start = if pointer.button_pressed(PointerButton::Middle) {
            pointer.press_origin().filter(|pt| viewport.contains(*pt))
        } else {
            previous
        };
        (
            start,
            pointer.latest_pos(),
            i.focused && pointer.button_down(PointerButton::Middle),
        )
    });
    let pos = pos?;
    let delta = pos - start?;
    if held {
        ctx.data_mut(|d| d.insert_temp(grab_id(), pos));
    }
    Some(delta)
}

pub fn layout(ctx: &Context, state: &State, size: Vec2, offset: Vec2) -> (Rect, Vec2) {
    let settings = state.page == Page::Settings;
    // All settings tabs share the same header and scrollable workspace.
    let minimum = vec2(1440., 900.);
    let bounds = Rect::from_min_size(Pos2::ZERO, size.max(minimum));
    let range = bounds.size() - size;
    let id = Id::new("workspace-scroll");
    let key = (
        state.page,
        if settings {
            Some(state.atlas.tab)
        } else {
            None
        },
        options().scale,
    );
    let mut shift = ctx
        .data(|d| d.get_temp::<((Page, Option<atlas::SettingsTab>, usize), Vec2)>(id))
        .filter(|v| v.0 == key)
        .map_or(Vec2::ZERO, |v| v.1);
    let enabled = state.menu.is_none() && state.message.is_none();
    let wheel = ctx
        .data_mut(|d| d.remove_temp::<Vec2>(id.with("wheel")))
        .unwrap_or_default();
    let viewport = Rect::from_min_size(offset.to_pos2(), size);
    if let Some(delta) = grab_delta(ctx, viewport, enabled && range.max_elem() >= 1.) {
        shift -= delta;
    } else if enabled {
        shift -= wheel;
    }
    shift = shift.clamp(Vec2::ZERO, range.max(Vec2::ZERO));
    // Keep manual scrolling available over zoomable maps and plots.
    for axis in 0..2 {
        if range[axis] < 1. {
            continue;
        }
        let cross = 1 - axis;
        let mut dims = size - Vec2::splat(12.);
        dims[cross] = 11.;
        let mut pos = offset.to_pos2();
        pos[cross] += size[cross] - 12.;
        Area::new(id.with(axis))
            .order(Order::Middle)
            .fixed_pos(pos)
            .default_size(dims)
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_min_size(dims);
                let track = Rect::from_min_size(pos, dims);
                let response = ui.interact(track, id.with(("drag", axis)), Sense::click_and_drag());
                let len = dims[axis] * size[axis] / bounds.size()[axis];
                let travel = dims[axis] - len;
                if enabled && response.dragged_by(PointerButton::Primary) {
                    shift[axis] = (shift[axis]
                        + response.drag_delta()[axis] * range[axis] / travel)
                        .clamp(0., range[axis]);
                } else if enabled
                    && response.clicked()
                    && let Some(pt) = response.interact_pointer_pos()
                {
                    shift[axis] = ((pt[axis] - pos[axis] - len / 2.) * range[axis] / travel)
                        .clamp(0., range[axis]);
                }
                let start = travel * shift[axis] / range[axis];
                let mut thumb = track;
                thumb.min[axis] += start;
                thumb.max[axis] = thumb.min[axis] + len;
                ui.painter().rect_filled(track, 4, tone().paper);
                ui.painter().rect_filled(
                    thumb.shrink(2.),
                    4,
                    if response.hovered() || response.dragged() {
                        tone().tab
                    } else {
                        tone().mute
                    },
                );
            });
    }
    ctx.data_mut(|d| d.insert_temp(id, (key, shift)));
    (bounds, shift)
}

// Inner scroll areas and zoom targets get first use of the wheel. Apply any
// remaining movement next frame so painting and hit testing use one transform.
pub fn scroll(ctx: &Context, state: &State, range: Vec2, shift: Vec2) {
    if grabbing(ctx) || state.menu.is_some() || state.message.is_some() || range.max_elem() < 1. {
        return;
    }
    let delta = ctx.input(|i| i.smooth_scroll_delta);
    if (shift - delta).clamp(Vec2::ZERO, range.max(Vec2::ZERO)) != shift {
        ctx.data_mut(|d| d.insert_temp(Id::new("workspace-scroll").with("wheel"), delta));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_preferences_and_invalid_values_use_defaults() {
        let old: locale::Preferences = serde_json::from_str(r#"{"language":2}"#).unwrap();
        assert_eq!(old.interface, Options::default());
        let mut opts = Options {
            scale: 9,
            font: 99,
            density: 5,
            speed: 51,
            tooltips: true,
            reduced: true,
        };
        opts.validate();
        assert_eq!(
            opts,
            Options {
                reduced: true,
                ..Default::default()
            }
        );
    }
    #[test]
    fn reduced_motion_preserves_speed_across_reload() {
        let mut prefs = locale::prefs();
        prefs.interface = Options {
            scale: 4,
            font: 1,
            density: 0,
            speed: 50,
            tooltips: true,
            reduced: true,
        };
        locale::set(serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap());
        assert_eq!(duration(0.5), 0.085);
        assert_eq!(travel(7.), 0.);
        assert_eq!(options().font, 1);
        assert_eq!(options().factor(), 1.5);
        assert_eq!(density(), -1.);
        prefs = locale::prefs();
        prefs.interface.reduced = false;
        locale::set(prefs);
        assert_eq!(duration(0.5), 1.);
        assert_eq!(travel(7.), 7.);
    }

    #[test]
    fn enlarged_workspace_can_scroll_and_resets_when_switching_pages() {
        let ctx = Context::default();
        let mut state = State::atlas_boot(&ctx);
        state.page = Page::Explore;
        let mut prefs = locale::prefs();
        prefs.interface.scale = 4;
        locale::set(prefs);
        let frame = |state: &State, events| {
            let mut shift = Vec2::ZERO;
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(r(0., 0., 960., 628.)),
                    ..Default::default()
                },
                |ctx| {
                    shift = layout(ctx, state, vec2(960., 600.), vec2(0., 28.)).1;
                },
            );
            shift
        };
        for _ in 0..3 {
            frame(&state, vec![]);
        }
        for pos in [pos2(944., 622.), pos2(954., 612.)] {
            frame(&state, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &state,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        }
        assert_eq!(frame(&state, vec![]), vec2(480., 300.));
        state.page = Page::Settings;
        state.atlas.tab = atlas::SettingsTab::Interface;
        assert_eq!(frame(&state, vec![]), Vec2::ZERO);
    }

    #[test]
    fn middle_drag_moves_content_in_both_axes_and_stops_on_release() {
        let ctx = Context::default();
        let state = State::atlas_boot(&ctx);
        let frame = |events| {
            let mut shift = Vec2::ZERO;
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(r(0., 0., 960., 628.)),
                    ..Default::default()
                },
                |ctx| {
                    shift = layout(ctx, &state, vec2(960., 600.), vec2(0., 28.)).1;
                },
            );
            shift
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Middle,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let start = pos2(700., 500.);
        frame(vec![Event::PointerMoved(start), button(start, true)]);
        assert!(grabbing(&ctx));
        assert_eq!(
            frame(vec![Event::PointerMoved(pos2(600., 450.))]),
            vec2(100., 50.)
        );
        assert_eq!(
            frame(vec![Event::PointerMoved(pos2(100., 100.))]),
            vec2(480., 300.)
        );
        let stop = pos2(160., 120.);
        assert_eq!(frame(vec![Event::PointerMoved(stop)]), vec2(420., 280.));
        frame(vec![button(stop, false)]);
        assert!(!grabbing(&ctx));
        assert_eq!(frame(vec![Event::PointerMoved(start)]), vec2(420., 280.));
        let title = pos2(300., 10.);
        frame(vec![Event::PointerMoved(title), button(title, true)]);
        assert_eq!(frame(vec![Event::PointerMoved(start)]), vec2(420., 280.));
    }

    #[test]
    fn interface_controls_retain_speed_and_reset_only_this_tab() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        app.state.page = Page::Settings;
        app.state.atlas.tab = atlas::SettingsTab::Interface;
        locale::set(locale::Preferences {
            language: 1,
            sunday: true,
            ..Default::default()
        });
        let mut time = 0.;
        let mut click = |x, y| {
            let pos = pos2(x, y);
            for events in [
                vec![Event::PointerMoved(pos)],
                vec![Event::PointerMoved(pos)],
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
                vec![],
                vec![],
            ] {
                time += 0.3;
                let input = RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(r(
                        0.,
                        0.,
                        1440. / ctx.zoom_factor(),
                        942. / ctx.zoom_factor(),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.frame(ctx));
            }
        };
        click(142. + 2.5 * 668. / font_choices().len() as f32, 408.);
        assert_eq!(options().font, 2);
        click(804., 520.);
        assert_eq!(options().speed, 200);
        click(790., 591.);
        assert!(options().reduced);
        click(150., 520.);
        assert_eq!(options().speed, 200);
        click(790., 650.);
        assert!(!options().tooltips);
        click(230., 750.);
        assert_eq!(options().density, 0);
        click(740., 292.);
        assert_eq!(options().scale, 4);
        // The font stays below scale at both enlarged sizes.
        for scale in [4, 3] {
            assert_eq!(options().scale, scale);
            click(142. + 1.5 * 668. / font_choices().len() as f32, 408.);
            assert_eq!(options().font, 1);
            click(142. + 2.5 * 668. / font_choices().len() as f32, 408.);
            assert_eq!(options().font, 2);
            if scale == 4 {
                click(600., 292.);
            }
        }
        click(340., 292.);
        assert_eq!(options().scale, 1);
        click(1240., 850.);
        assert_eq!(options(), Options::default());
        assert!(locale::prefs().sunday);
    }

    #[test]
    fn tooltips_filter_explanations_and_keep_values() {
        let ctx = Context::default();
        let mut prefs = locale::prefs();
        let id = Id::new("pointer-tip-request");
        for enabled in [true, false] {
            prefs.interface.tooltips = enabled;
            locale::set(prefs);
            let _ = ctx.run(
                RawInput {
                    events: vec![Event::PointerMoved(pos2(40., 40.))],
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        egui_tooltip(ui, "Baseline");
                        assert_eq!(
                            ctx.data_mut(|d| d.remove_temp::<(String, Pos2)>(id))
                                .is_some(),
                            enabled
                        );
                        data_tip(ui, "9.3 °C");
                        assert!(
                            ctx.data_mut(|d| d.remove_temp::<(String, Pos2)>(id))
                                .is_some()
                        );
                    });
                },
            );
        }
    }
    #[test]
    fn wheel_on_sidebar_scrolls_but_map_retains_zoom() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        let mut prefs = locale::prefs();
        prefs.interface.scale = 4;
        locale::set(prefs);
        let mut time = 0.;
        let mut frame = |events| {
            time += 0.05;
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(
                    0.,
                    0.,
                    1440. / ctx.zoom_factor(),
                    942. / ctx.zoom_factor(),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.frame(ctx));
            window::offset(&ctx) - origin(&ctx)
        };
        let wheel = |dy| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., dy),
            modifiers: Modifiers::NONE,
        };
        for _ in 0..6 {
            frame(vec![]);
        }
        frame(vec![Event::PointerMoved(pos2(430., 230.)), wheel(-100.)]);
        for _ in 0..8 {
            assert_eq!(frame(vec![]).y, 0.);
        }
        let edge = pos2(944., 622.);
        frame(vec![Event::PointerMoved(edge)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos: edge,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        assert_eq!(frame(vec![]).x, 480.);
        frame(vec![Event::PointerMoved(pos2(810., 250.)), wheel(-100.)]);
        for _ in 0..6 {
            frame(vec![]);
        }
        assert!(frame(vec![]).y > 80.);
        frame(vec![wheel(100.)]);
        for _ in 0..6 {
            frame(vec![]);
        }
        assert!(frame(vec![]).y < 10.);
    }
}
