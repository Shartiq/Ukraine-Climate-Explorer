use super::*;
use std::path::{Path, PathBuf};

pub(super) enum Notice {
    Exported {
        path: PathBuf,
        rows: usize,
        copied: bool,
        folder_error: bool,
    },
    Info(&'static str),
    Error(String),
}

impl Notice {
    pub fn show(
        &mut self,
        ctx: &Context,
        art: &Art,
        open_folder: impl FnOnce(&Path) -> bool,
    ) -> bool {
        let export = matches!(self, Self::Exported { .. });
        let id = Id::new(("notice", export));
        let width = if export { 472. } else { 440. };
        let (title, detail, color) = match self {
            Self::Exported {
                folder_error: true, ..
            } => (
                "CSV exported",
                "Could not open the folder. You can still copy the path.".into(),
                ORANGE,
            ),
            Self::Exported { rows, .. } => (
                "CSV exported",
                format!("{rows} {} saved", if *rows == 1 { "row" } else { "rows" }),
                GREEN,
            ),
            Self::Info(msg) => ("Ukraine Climate Explorer", msg.to_string(), GOLD),
            Self::Error(msg) => ("Something went wrong", msg.clone(), ORANGE),
        };
        let detail = ctx.fonts(|f| f.layout(detail, font(13.), MID, width - 100.));
        let file_info = if let Self::Exported { path, .. } = self {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let dir = path.parent().unwrap_or(path).display().to_string();
            Some(ctx.fonts(|f| {
                (
                    f.layout(name, font(14.), FG, width - 102.),
                    f.layout(dir, font(12.), MID, width - 102.),
                )
            }))
        } else {
            None
        };
        let header = 69. + detail.size().y.min(150.);
        let file_height = file_info.as_ref().map_or(0., |(name, dir)| {
            34. + name.size().y.min(72.) + dir.size().y.min(92.)
        });
        let size = vec2(width, header + file_height + 78.);
        let area = Modal::default_area(id)
            .default_size(size)
            .anchor(Align2::CENTER_CENTER, window::offset(ctx) * 0.5);
        let result = Modal::new(id)
            .area(area)
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha(128))
            .show(ctx, |ui| {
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
                    center(p, badge, if color == GOLD { "i" } else { "!" }, 18., color);
                }
                text(p, b.left() + 75., b.top() + 31., title, 18., FG);
                wrapped(ui, pos(75., 48.), detail, 150.);
                let close = Rect::from_center_size(pos(width - 31., 31.), Vec2::splat(28.));
                let response = hit(ui, close);
                let hover = ctx.animate_bool_with_time(response.id, response.hovered(), 0.15);
                p.rect_filled(close, 8, white((hover * 24.) as u8));
                for dy in [-5., 5.] {
                    let v = vec2(5., dy);
                    p.line_segment(
                        [close.center() - v, close.center() + v],
                        (1.5, MID.lerp_to_gamma(FG, hover)),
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
                ) = (self, file_info)
                {
                    let file =
                        Rect::from_min_size(pos(20., header), vec2(width - 40., file_height));
                    card(p, file);
                    c.icon(19, file.min + vec2(25., file.height() * 0.5), 20., GOLD);
                    let dir_y = 20. + name.size().y.min(72.);
                    wrapped(ui, file.min + vec2(46., 14.), name, 72.);
                    wrapped(ui, file.min + vec2(46., dir_y), dir, 92.);
                    if c.button(
                        ui,
                        r(b.left() + 20., bottom, 130., 38.),
                        None,
                        if *copied { "Path copied" } else { "Copy path" },
                        Kind::Normal,
                    ) {
                        ctx.copy_text(path.display().to_string());
                        *copied = true;
                    }
                    if c.button(
                        ui,
                        r(b.left() + 160., bottom, 170., 38.),
                        Some(24),
                        "Open folder",
                        Kind::Gold,
                    ) {
                        *folder_error = !path.parent().is_some_and(open_folder);
                    }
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
        result.inner || result.should_close()
    }
}

// Long Windows paths and network errors wrap within the card.
fn wrapped(ui: &mut Ui, at: Pos2, galley: std::sync::Arc<Galley>, limit: f32) {
    if galley.size().y <= limit {
        ui.painter().galley(at, galley, MID);
    } else {
        let bounds = Rect::from_min_size(at, vec2(galley.size().x + 8., limit));
        let mut child = ui.new_child(UiBuilder::new().max_rect(bounds));
        ScrollArea::vertical()
            .max_height(limit)
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, MID);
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
    assert!(click(button("Done")).0);
}
