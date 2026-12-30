use super::*;
use std::path::{Path, PathBuf};

pub(super) enum Notice {
    Licenses(about::Licenses),
    Feedback(about::feedback::Form),
    Exported {
        path: PathBuf,
        rows: usize,
        copied: bool,
        folder_error: bool,
    },
    Confirm {
        title: &'static str,
        detail: String,
        button: &'static str,
        accepted: bool,
        operation: storage::Operation,
    },
    Info(&'static str),
    StorageError(String),
    Error(failure::Failure),
}

impl Notice {
    pub fn show(
        &mut self,
        ctx: &Context,
        art: &Art,
        open_folder: impl FnOnce(&Path) -> bool,
    ) -> bool {
        if let Self::Licenses(panel) = self {
            return panel.show(ctx, art);
        }
        if let Self::Feedback(form) = self {
            return form.show(ctx, art);
        }
        let export = matches!(self, Self::Exported { .. });
        let confirm = matches!(self, Self::Confirm { .. });
        let id = Id::new(("notice", export, confirm));
        let close_id = id.with("closing");
        let closing = ctx.data(|d| d.get_temp::<bool>(close_id).unwrap_or(false));
        let Some((_, alpha)) =
            motion::popup(ctx, id.with("fade"), (!closing).then_some(()), 0.21, 0.16)
        else {
            ctx.data_mut(|d| d.remove::<bool>(close_id));
            ctx.request_repaint();
            return true;
        };
        let width = if export { 472. } else { 440. };
        let (title, detail, color) = match self {
            Self::Licenses(_) | Self::Feedback(_) => unreachable!(),
            Self::Exported {
                folder_error: true, ..
            } => (
                "CSV exported",
                tr("Could not open the folder. You can still copy the path.").into(),
                tone().hot,
            ),
            Self::Exported { rows, .. } => (
                "CSV exported",
                locale::msg(
                    "{0} saved",
                    &[&locale::count(*rows, "row", "rows.few", "rows")],
                ),
                success(),
            ),
            Self::Confirm { title, detail, .. } => (*title, detail.clone(), tone().hot),
            Self::Info(msg) => ("Ukraine Climate Explorer", tr(msg).to_string(), tone().a),
            Self::StorageError(msg) => ("Something went wrong", tr(msg).to_owned(), tone().hot),
            Self::Error(f) => (f.title, f.detail.clone(), tone().hot),
        };
        // Reserve room for the close control in both languages.
        let title =
            ctx.fonts(|f| f.layout(tr(title).to_owned(), font(18.), tone().ink, width - 132.));
        let detail_y = (20. + title.size().y + 5.).max(48.);
        let detail = ctx.fonts(|f| f.layout(detail, font(13.), tone().mute, width - 100.));
        let file_info = if let Self::Exported { path, .. } = self {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let dir = path.parent().unwrap_or(path).display().to_string();
            Some(ctx.fonts(|f| {
                (
                    f.layout(name, font(14.), tone().ink, width - 102.),
                    f.layout(dir, font(12.), tone().mute, width - 102.),
                )
            }))
        } else {
            None
        };
        let header = detail_y + 21. + detail.size().y.min(150.);
        let file_height = file_info.as_ref().map_or(0., |(name, dir)| {
            34. + name.size().y.min(72.) + dir.size().y.min(92.)
        });
        let size = vec2(width, header + file_height + 78.);
        let area = Modal::default_area(id)
            .fade_in(false)
            .default_size(size)
            .anchor(Align2::CENTER_CENTER, window::offset(ctx) * 0.5);
        let result = Modal::new(id)
            .area(area)
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((128. * alpha) as u8))
            .show(ctx, |ui| {
                ui.multiply_opacity(alpha);
                let (b, _) = ui.allocate_exact_size(size, Sense::hover());
                let c = Canvas {
                    p: ui.painter().clone(),
                    art,
                    uv: None,
                    street_blur: None,
                };
                let p = &c.p;
                let pos = |x, y| b.min + vec2(x, y);
                c.dropdown_glass(b);
                let badge = pos(41., 42.);
                p.circle(
                    badge,
                    20.,
                    color.gamma_multiply(0.11),
                    (1., color.gamma_multiply(0.36)),
                );
                if export {
                    p.add(Shape::line(
                        vec![
                            badge + vec2(-8., 0.),
                            badge + vec2(-2., 6.),
                            badge + vec2(9., -6.),
                        ],
                        (2.4, color),
                    ));
                } else {
                    center(
                        p,
                        badge,
                        if color == tone().a { "i" } else { "!" },
                        18.,
                        color,
                    );
                }
                p.galley(pos(75., 20.), title, tone().ink);
                wrapped(ui, pos(75., detail_y), detail, 150.);
                let close = Rect::from_center_size(pos(width - 31., 31.), Vec2::splat(28.));
                let response = hit(ui, close);
                let hover = ctx.animate_bool_with_time(
                    response.id,
                    response.hovered(),
                    crate::interface::duration(0.15),
                );
                p.rect_filled(close, 8, white((hover * 24.) as u8));
                for dy in [-5., 5.] {
                    let v = vec2(5., dy);
                    p.line_segment(
                        [close.center() - v, close.center() + v],
                        (1.5, tone().mute.lerp_to_gamma(tone().ink, hover)),
                    );
                }
                let bottom = b.bottom() - 58.;
                if let (
                    Self::Exported {
                        path,
                        copied,
                        folder_error,
                        ..
                    },
                    Some((name, dir)),
                ) = (&mut *self, file_info)
                {
                    let file =
                        Rect::from_min_size(pos(20., header), vec2(width - 40., file_height));
                    card(p, file);
                    c.icon(19, file.min + vec2(25., file.height() * 0.5), 20., tone().a);
                    let dir_y = 20. + name.size().y.min(72.);
                    wrapped(ui, file.min + vec2(46., 14.), name, 72.);
                    wrapped(ui, file.min + vec2(46., dir_y), dir, 92.);
                    if c.button(
                        ui,
                        r(b.left() + 20., bottom, 130., 38.),
                        None,
                        if *copied { "Path copied" } else { "Copy path" },
                        Kind::Normal,
                    ) && !closing
                    {
                        ctx.copy_text(path.display().to_string());
                        *copied = true;
                    }
                    if c.button(
                        ui,
                        r(b.left() + 160., bottom, 170., 38.),
                        Some(24),
                        "Open folder",
                        Kind::Gold,
                    ) && !closing
                    {
                        *folder_error = !path.parent().is_some_and(open_folder);
                    }
                }
                let action = match self {
                    Self::Confirm {
                        button, accepted, ..
                    } => Some((*button, accepted)),
                    Self::Error(f) if f.retry.is_some() => Some(("Try again", &mut f.accepted)),
                    _ => None,
                };
                if let Some((button, accepted)) = action {
                    let cancel = c.button(
                        ui,
                        r(b.left() + 20., bottom, 152., 38.),
                        None,
                        "Cancel",
                        Kind::Normal,
                    );
                    if c.button(
                        ui,
                        r(b.left() + 182., bottom, width - 202., 38.),
                        None,
                        button,
                        Kind::Gold,
                    ) && !closing
                    {
                        *accepted = true;
                    }
                    return *accepted || cancel || response.clicked();
                }
                let left = b.left() + if export { 340. } else { 20. };
                let done = c.button(
                    ui,
                    r(left, bottom, b.right() - 20. - left, 38.),
                    None,
                    "Done",
                    if export { Kind::Normal } else { Kind::Gold },
                );
                done || response.clicked()
            });
        if !closing && (result.inner || result.should_close()) {
            ctx.data_mut(|d| d.insert_temp(close_id, true));
            ctx.request_repaint();
        }
        false
    }
}

// Long Windows paths and network errors wrap within the card.
fn wrapped(ui: &mut Ui, at: Pos2, galley: std::sync::Arc<Galley>, limit: f32) {
    if galley.size().y <= limit {
        ui.painter().galley(at, galley, tone().mute);
    } else {
        let bounds = Rect::from_min_size(at, vec2(galley.size().x + 8., limit));
        let mut child = ui.new_child(UiBuilder::new().max_rect(bounds));
        ScrollArea::vertical()
            .max_height(limit)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, tone().mute);
            });
    }
}

#[cfg(test)]
#[test]
fn export_notice_copies_the_whole_path_and_closes() {
    let ctx = Context::default();
    fonts(&ctx);
    let art = Art::new(&ctx);
    let path = PathBuf::from(
        "C:/Users/Катерина/Documents/Ukraine Climate Explorer/Export/UCE-20261227-010203-000.csv",
    );
    let mut notice = Notice::Exported {
        path: path.clone(),
        rows: 729,
        copied: false,
        folder_error: false,
    };
    let opened = std::cell::RefCell::new(None);
    let mut frame = |events| {
        let mut closed = false;
        let out = ctx.run(
            RawInput {
                screen_rect: Some(r(0., 0., 1440., 942.)),
                events,
                ..Default::default()
            },
            |ctx| {
                closed = notice.show(ctx, &art, |dir| {
                    opened.replace(Some(dir.to_owned()));
                    true
                });
            },
        );
        (closed, out)
    };
    for _ in 0..14 {
        assert!(!frame(vec![]).0);
    }
    let (_, out) = frame(vec![]);
    let button = |label| {
        out.shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap()
    };
    let mut click = |pos| {
        frame(vec![Event::PointerMoved(pos)]);
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert!(!frame(vec![event(true)]).0);
        frame(vec![event(false)])
    };
    assert!(!click(button("Open folder")).0);
    assert_eq!(opened.borrow().as_deref(), path.parent());
    let (closed, out) = click(button("Copy path"));
    assert!(!closed);
    assert!(
        out.platform_output.commands.iter().any(
            |cmd| matches!(cmd,OutputCommand::CopyText(s) if s == &path.display().to_string())
        )
    );
    assert!(!click(button("Done")).0);
    assert!(!frame(vec![]).0);
    assert!((0..20).any(|_| frame(vec![]).0));
}

#[cfg(test)]
#[test]
fn notice_and_map_warning_fade_and_modal_blocks_the_page() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Explorer {
        state: State::atlas_boot(&ctx),
        art: Art::new(&ctx),
    };
    let frame = |app: &mut Explorer, time, events| {
        let input = RawInput {
            screen_rect: Some(r(0., 0., 1440., 900.)),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run(window::windowed(&ctx, input), |ctx| app.frame(ctx))
    };
    let alpha = |out: FullOutput, label: &str| {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    // egui's Painter applies opacity directly to glyph vertex colours.
                    let color = t.override_text_color.unwrap_or_else(|| {
                        t.galley
                            .rows
                            .iter()
                            .flat_map(|row| &row.visuals.mesh.vertices)
                            .map(|v| v.color)
                            .max_by_key(|c| c.a())
                            .unwrap_or(t.fallback_color)
                    });
                    let ink = if color == Color32::PLACEHOLDER {
                        t.fallback_color
                    } else {
                        color
                    };
                    Some(t.opacity_factor * f32::from(ink.a()) / 255.)
                }
                _ => None,
            })
            .unwrap_or(0.)
    };
    let _ = frame(&mut app, 0., vec![]);
    app.state.addresses.outside_until = 3.3;
    let warning = "Select a location within Ukraine";
    let _ = frame(&mut app, 1., vec![]);
    let entering = alpha(frame(&mut app, 1.06, vec![]), warning);
    assert!(entering > 0. && entering < 1., "{entering}");
    assert_eq!(alpha(frame(&mut app, 2., vec![]), warning), 1.);
    let _ = frame(&mut app, 3.13, vec![]);
    let leaving = alpha(frame(&mut app, 3.2, vec![]), warning);
    assert!(leaving > 0. && leaving < 1.);
    assert_eq!(alpha(frame(&mut app, 3.4, vec![]), warning), 0.);
    for (i, point) in [None, Some(pos2(48., 421.)), Some(pos2(909., 400.))]
        .into_iter()
        .enumerate()
    {
        let start = 5. + i as f64;
        app.state.message = Some(Notice::Info("Select a location before saving."));
        let _ = frame(&mut app, start, vec![]);
        let entering = alpha(frame(&mut app, start + 0.08, vec![]), "Done");
        assert!(entering > 0. && entering < 1., "{entering}");
        let _ = frame(&mut app, start + 0.3, vec![]);
        if let Some(pos) = point {
            let _ = frame(&mut app, start + 0.32, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let _ = frame(
                    &mut app,
                    start + if pressed { 0.34 } else { 0.36 },
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        } else {
            let _ = frame(
                &mut app,
                start + 0.36,
                vec![Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert!(app.state.message.is_some());
        let _ = frame(&mut app, start + 0.38, vec![]);
        let leaving = alpha(frame(&mut app, start + 0.45, vec![]), "Done");
        assert!(leaving > 0. && leaving < 1., "case {i}: {leaving}");
        let _ = frame(&mut app, start + 0.63, vec![]);
        assert!(app.state.message.is_none());
        assert!(app.state.page == Page::Explore);
        let _ = frame(&mut app, start + 0.8, vec![]);
    }
}
