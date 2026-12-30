//! UCE mark in a shared 64 × 40 design space.
use super::*;

fn accent(t: Tone) -> Color32 {
    if t.light { t.button } else { t.a }
}

pub fn logo(p: &Painter, rect: Rect) {
    let t = tone();
    draw(p, rect, t.paper.lerp_to_gamma(t.map, 0.10), t);
}

fn background(t: Tone) -> Color32 {
    t.surface
        .lerp_to_gamma(accent(t), if t.light { 0.13 } else { 0.11 })
}

pub fn badge(p: &Painter, rect: Rect) {
    let t = tone();
    let tint = accent(t);
    let bg = background(t);
    p.rect(
        rect,
        (rect.width() * 0.26).round() as u8,
        bg,
        (1., bg.lerp_to_gamma(tint, 0.22)),
        StrokeKind::Inside,
    );
    let scale = rect.width() / 72.;
    draw(
        p,
        Rect::from_center_size(rect.center(), vec2(64., 40.) * scale),
        bg,
        t,
    );
}

fn draw(p: &Painter, rect: Rect, bg: Color32, t: Tone) {
    let scale = rect.width() / 64.;
    paths(rect, bg, t, |points, width, color| {
        let w = width * scale;
        for end in [points[0], points[points.len() - 1]] {
            p.circle_filled(end, w * 0.5, color);
        }
        p.add(Shape::line(points, (w, color)));
    });
}

fn paths(rect: Rect, bg: Color32, t: Tone, mut stroke: impl FnMut(Vec<Pos2>, f32, Color32)) {
    let scale = rect.width() / 64.;
    let point = |x, y| rect.min + vec2(x, y) * scale;
    let arc = |x: f32, y: f32, rx: f32, ry: f32, steps: usize| {
        (0..=steps).map(move |i| {
            let a = std::f32::consts::PI * i as f32 / steps as f32;
            point(x - rx * a.cos(), y - ry * a.sin())
        })
    };
    stroke(arc(32., 34., 28., 29., 48).collect(), 7., accent(t));

    // A narrow cutout keeps the letters distinct where they cross the arch.
    for (width, ink) in [(6.2, bg), (3.6, t.ink)] {
        let mut u = vec![point(6., 18.)];
        u.extend(arc(12.75, 23., 6.75, -4.7, 16));
        u.push(point(19.5, 18.));
        stroke(u, width, ink);
        for left in [26., 46.] {
            let mut curve = vec![point(left + 13., 18.)];
            curve.extend(arc(left + 5., 23., 5., 5., 16).map(|pt| {
                let v = pt - point(left + 5., 23.);
                point(left + 5., 23.) + vec2(v.y, v.x)
            }));
            curve.push(point(left + 13., 28.));
            stroke(curve, width, ink);
        }
        stroke(vec![point(52.5, 23.), point(59., 23.)], width, ink);
    }
}

#[cfg(windows)]
pub mod taskbar {
    use super::*;
    use image::{ImageEncoder, Rgba, RgbaImage};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, SendMessageW,
        WM_SETICON,
    };

    // Rasterize the same strokes as the About badge at 4x for clean small icons.
    pub(crate) fn bitmap(t: Tone) -> RgbaImage {
        let bg = background(t);
        let mut img = RgbaImage::from_fn(256, 256, |x, y| {
            let corner =
                (vec2(x as f32 - 127.5, y as f32 - 127.5).abs() - Vec2::splat(62.)).max(Vec2::ZERO);
            if corner.length_sq() <= 66. * 66. {
                Rgba(bg.to_array())
            } else {
                Rgba([0; 4])
            }
        });
        let scale = 256. / 72.;
        let rect = Rect::from_center_size(pos2(128., 128.), vec2(64., 40.) * scale);
        paths(rect, bg, t, |pts, width, ink| {
            let radius = width * scale / 2.;
            for line in pts.windows(2) {
                let a = line[0];
                let v = line[1] - a;
                let bounds = Rect::from_two_pos(a, line[1])
                    .expand(radius)
                    .intersect(r(0., 0., 256., 256.));
                for y in bounds.top() as u32..bounds.bottom().ceil() as u32 {
                    for x in bounds.left() as u32..bounds.right().ceil() as u32 {
                        let d = pos2(x as f32 + 0.5, y as f32 + 0.5) - a;
                        let nearest = v * (d.dot(v) / v.length_sq()).clamp(0., 1.);
                        if (d - nearest).length_sq() <= radius * radius {
                            img.put_pixel(x, y, Rgba(ink.to_array()));
                        }
                    }
                }
            }
        });
        image::imageops::resize(&img, 64, 64, image::imageops::FilterType::Triangle)
    }

    struct Icon(HICON);
    impl Icon {
        fn new(t: Tone) -> Option<Self> {
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(&bitmap(t), 64, 64, image::ExtendedColorType::Rgba8)
                .ok()?;
            // SAFETY: the complete PNG buffer is live during this synchronous call.
            let handle = unsafe {
                CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x30000, 64, 64, 0)
            };
            (!handle.is_null()).then(|| Self(handle))
        }
    }
    impl Drop for Icon {
        fn drop(&mut self) {
            // SAFETY: this is our own non-shared icon, never a handle returned by WM_SETICON.
            unsafe {
                DestroyIcon(self.0);
            }
        }
    }

    // Keep the icon handles alive until the window thread exits.
    thread_local! {
        static ICONS:[std::cell::OnceCell<Option<Icon>>;THEMES.len()]=Default::default();
    }
    pub fn update(ctx: &Context, frame: &eframe::Frame) {
        let id = Id::new("taskbar-theme");
        let index = palette();
        if ctx.data(|d| d.get_temp::<usize>(id)) == Some(index) {
            return;
        }
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as _;
        let icon = ICONS.with(|icons| {
            icons[index]
                .get_or_init(|| Icon::new(THEMES[index]))
                .as_ref()
                .map(|i| i.0)
        });
        if let Some(icon) = icon {
            // winit's set_window_icon only updates ICON_SMALL. The taskbar uses ICON_BIG.
            for kind in [ICON_BIG, ICON_SMALL] {
                // SAFETY: the frame owns this HWND and the icon outlives the window.
                unsafe {
                    SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
                }
                #[cfg(feature = "proof")]
                {
                    use windows_sys::Win32::UI::WindowsAndMessaging::WM_GETICON;
                    assert_eq!(
                        unsafe { SendMessageW(hwnd, WM_GETICON, kind as usize, 0) },
                        icon as isize
                    );
                }
            }
            ctx.data_mut(|d| d.insert_temp(id, index));
        }
    }
    #[test]
    fn native_icons_use_each_palette() {
        for t in THEMES {
            let image = bitmap(t);
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert_eq!(image.get_pixel(32, 5).0, background(t).to_array());
            assert_eq!(image.get_pixel(32, 19).0, accent(t).to_array());
            assert!(Icon::new(t).is_some());
        }
    }
}
