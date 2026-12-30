//! Street tiles are read locally as soon as they become visible. The network
//! only refreshes visible misses or expired images at the requested detail level.
use super::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::Read,
    sync::{Arc, Mutex},
    time::Duration,
};

// A download started before a cache clear must not put its tile back.
static CACHE_GENERATION: Mutex<u64> = Mutex::new(0);
pub(super) fn invalidate_downloads() {
    *CACHE_GENERATION.lock().unwrap() += 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Tile {
    z: u8,
    x: u32,
    y: u32,
}
impl Tile {
    fn parent(self) -> Self {
        Self {
            z: self.z - 1,
            x: self.x / 2,
            y: self.y / 2,
        }
    }
    fn crop(self, level: u8) -> Rect {
        let n = 1u32 << (self.z - level);
        let side = 1. / n as f32;
        r(
            (self.x % n) as f32 * side,
            (self.y % n) as f32 * side,
            side,
            side,
        )
    }
    fn path(self) -> std::path::PathBuf {
        let Self { z, x, y } = self;
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("UCE Atlas/osm");
        dir.join(format!("{z}-{x}-{y}.png"))
    }
    fn cached(self, theme: usize) -> (Option<ColorImage>, bool) {
        let path = self.path();
        let image = fs::read(&path)
            .ok()
            .as_deref()
            .and_then(|bytes| decode(bytes, theme));
        let stale = image.is_some()
            && fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .is_none_or(|time| {
                    time.elapsed().unwrap_or_default() >= Duration::from_secs(7 * 86400)
                });
        (image, stale)
    }
    fn fetch(self, agent: &ureq::Agent, theme: usize, generation: u64) -> Option<ColorImage> {
        let Self { z, x, y } = self;
        let url = format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png");
        let mut data = Vec::new();
        let mut reader = agent.get(&url).call().ok()?.into_reader().take(1024 * 1024);
        reader.read_to_end(&mut data).ok()?;
        let image = decode(&data, theme)?;
        let guard = CACHE_GENERATION.lock().unwrap();
        if generation != *guard {
            return Some(image);
        }
        let path = self.path();
        if let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
        {
            let _ = fs::write(path, data);
        }
        Some(image)
    }
}
// OSM labels and their halos are already anti-aliased in the source PNG.
// Keep the luminance ramp continuous within each hue, including brown POI
// lettering and blue names. Thresholding those shades erases thin strokes.
fn night_ink([r, g, b]: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = [r, g, b].map(f32::from);
    let v = 255. - (0.3 * r + 0.6 * g + 0.1 * b);
    let gray = [v + 20., v + 27., v + 36.];
    let (tint, coverage) = if b > r && b > g {
        (
            [v * 0.63 + 4., v * 1.15 + 31., v * 1.25 + 59.],
            (b - r - 18.) / 24.,
        )
    } else if g > r && g > b {
        (
            [v * 0.68, v * 1.13 + 9., v * 0.91 + 11.],
            (g - r - 10.) / 22.,
        )
    } else if r > b && r >= g {
        (
            [v * 1.08 + 72., v * 1.12 + 40., v * 0.75 + 15.],
            (r - b - 43.) / 34.,
        )
    } else {
        (gray, 0.)
    };
    std::array::from_fn(|i| (gray[i] + (tint[i] - gray[i]) * coverage.clamp(0., 1.)) as u8)
}
fn decode(bytes: &[u8], theme: usize) -> Option<ColorImage> {
    let mut img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgb8();
    if img.dimensions() != (256, 256) {
        return None;
    }
    if THEMES[theme].light {
        if theme == SUNRISE {
            for pixel in img.pixels_mut() {
                let [r, g, b] = pixel.0;
                pixel.0 = [r.saturating_add(g / 35), g, (b as u16 * 93 / 100) as u8];
            }
        } else if theme == BLOSSOM {
            for pixel in img.pixels_mut() {
                let [r, g, b] = pixel.0;
                pixel.0 = [
                    r.saturating_add(g / 22),
                    g.saturating_sub(g / 21),
                    b.saturating_add(g / 55),
                ];
            }
        } else if theme == 1 {
            for pixel in img.pixels_mut() {
                pixel[2] = (pixel[2] as f32 * 0.94) as u8;
            }
        }
        return Some(ColorImage::from_rgb([256, 256], &img));
    }
    for pixel in img.pixels_mut() {
        pixel.0 = night_ink(pixel.0);
        if theme == NOIR {
            let [r, g, b] = pixel.0;
            let gray = (r as u16 + 2 * g as u16 + b as u16) / 4;
            let channel = |c: u8| ((gray * 3 + c as u16) / 4).saturating_sub(12) as u8;
            pixel.0 = [channel(r), channel(g), channel(b)];
        } else if theme == BOREALIS {
            let [r, g, b] = pixel.0;
            pixel.0 = [
                r.saturating_sub(6),
                g.saturating_add(6),
                ((b as u16 * 3 + g as u16) / 4) as u8,
            ];
        }
    }
    // Restore local contrast lost to bilinear scaling, especially on house
    // numbers. Use a bounded luminance correction so hues and flat fills stay intact.
    let luma: Vec<i16> = img
        .pixels()
        .map(|p| (p[0] as i16 + 2 * p[1] as i16 + p[2] as i16) / 4)
        .collect();
    for (i, pixel) in img.pixels_mut().enumerate() {
        let x = i % 256;
        let y = i / 256;
        let around = luma[i - x.min(1)]
            + luma[i + (255 - x).min(1)]
            + luma[i - y.min(1) * 256]
            + luma[i + (255 - y).min(1) * 256];
        let contrast = ((4 * luma[i] - around) / 9).clamp(-14, 20);
        for c in &mut pixel.0 {
            *c = (*c as i16 + contrast).clamp(0, 255) as u8;
        }
    }
    Some(ColorImage::from_rgb([256, 256], &img))
}
struct Prepared {
    image: ColorImage,
    thumbnail: Option<image::RgbImage>,
}
impl Prepared {
    fn new(image: ColorImage, glass: bool) -> Self {
        if !glass {
            return Self {
                image,
                thumbnail: None,
            };
        }
        // Average the same 8x8 blocks used by the glass backdrop, off the UI thread.
        let thumbnail = image::RgbImage::from_fn(32, 32, |x, y| {
            let mut sum = [0_u32; 3];
            for row in y * 8..y * 8 + 8 {
                let start = (row * 256 + x * 8) as usize;
                for c in &image.pixels[start..start + 8] {
                    sum[0] += u32::from(c.r());
                    sum[1] += u32::from(c.g());
                    sum[2] += u32::from(c.b());
                }
            }
            image::Rgb(sum.map(|v| (v / 64) as u8))
        });
        Self {
            image,
            thumbnail: Some(thumbnail),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Disk,
    Network,
}
struct ResultTile {
    tile: Tile,
    source: Source,
    image: Option<Prepared>,
    stale: bool,
}

// Workers drain the newest visible list, without waiting for a UI frame per
// batch. Replacing the list on a pan drops obsolete jobs before they start.
#[derive(Default)]
struct Queue {
    jobs: VecDeque<Tile>,
    active: HashSet<Tile>,
    workers: usize,
}
impl Queue {
    fn replace(&mut self, tiles: impl Iterator<Item = Tile>) {
        self.jobs.clear();
        self.jobs
            .extend(tiles.filter(|id| !self.active.contains(id)));
    }
    fn take(&mut self) -> Option<Tile> {
        let tile = self.jobs.pop_front()?;
        self.active.insert(tile);
        Some(tile)
    }
}
#[derive(Default)]
struct Lane(Arc<Mutex<Queue>>);
impl Lane {
    fn schedule(
        &self,
        ctx: &Context,
        tiles: impl Iterator<Item = Tile>,
        agent: Option<&ureq::Agent>,
        tx: &mpsc::SyncSender<ResultTile>,
        glass: bool,
    ) {
        let mut queue = self.0.lock().unwrap();
        queue.replace(tiles);
        let limit = if agent.is_some() { 3 } else { 2 };
        let extra = queue.jobs.len().min(limit - queue.workers);
        queue.workers += extra;
        for _ in 0..extra {
            let (queue, tx, ctx, agent) = (self.0.clone(), tx.clone(), ctx.clone(), agent.cloned());
            let theme = palette();
            let generation = *CACHE_GENERATION.lock().unwrap();
            std::thread::spawn(move || {
                loop {
                    let tile = {
                        let mut q = queue.lock().unwrap();
                        let Some(tile) = q.take() else {
                            q.workers -= 1;
                            return;
                        };
                        tile
                    };
                    let (source, image, stale) = if let Some(agent) = &agent {
                        (Source::Network, tile.fetch(agent, theme, generation), false)
                    } else {
                        let (image, stale) = tile.cached(theme);
                        (Source::Disk, image, stale)
                    };
                    let result = ResultTile {
                        tile,
                        source,
                        image: image.map(|image| Prepared::new(image, glass)),
                        stale,
                    };
                    if tx.send(result).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
    }
    fn complete(&self, tile: Tile) {
        self.0.lock().unwrap().active.remove(&tile);
    }
    fn clear(&self) {
        self.0.lock().unwrap().jobs.clear();
    }
}
struct StreetTexture {
    handle: TextureHandle,
    loaded: f64,
    last_used: f64,
    thumbnail: Option<image::RgbImage>,
    stale: bool,
}
pub struct Streets {
    agent: ureq::Agent,
    tx: mpsc::SyncSender<ResultTile>,
    rx: Receiver<ResultTile>,
    disk: Lane,
    network: Lane,
    missing: HashSet<Tile>,
    failed: HashMap<Tile, f64>,
    textures: HashMap<Tile, StreetTexture>,
    last: Rect,
    level: u8,
    pub classic_glass: bool,
    blur: Option<TextureHandle>,
    settled: f64,
    destination: Rect,
}
impl Default for Streets {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(24);
        Self {
            agent: ureq::AgentBuilder::new()
                .user_agent("UkraineClimateExplorer/1.0 (Windows desktop climate explorer)")
                .timeout(Duration::from_secs(9))
                .build(),
            tx,
            rx,
            disk: Default::default(),
            network: Default::default(),
            missing: Default::default(),
            failed: Default::default(),
            textures: Default::default(),
            last: Rect::NOTHING,
            level: 0,
            classic_glass: false,
            blur: None,
            settled: 0.,
            destination: Rect::NOTHING,
        }
    }
}
const MAX_TILES: usize = 160;
fn world_width(uv: Rect, view: Rect) -> f64 {
    view.width() as f64 * 360. / (uv.width() as f64 * map::SPAN)
}
// Select detail in physical pixels (including application zoom and Windows
// display scaling). Tile geometry remains in logical points, independent of DPI.
fn level(uv: Rect, view: Rect, pixels_per_point: f32) -> u8 {
    let world = world_width(uv, view);
    let z = ((world * f64::from(pixels_per_point) / 256.).log2() + 0.12)
        .round()
        .clamp(0., 19.) as u8;
    // Keep the visible working set smaller than the LRU even on 4K+ displays.
    (0..=z)
        .rev()
        .find(|&z| {
            let side = world / (1u32 << z) as f64;
            let cols = (view.width() as f64 / side).ceil() as usize + 1;
            let rows = (view.height() as f64 / side).ceil() as usize + 1;
            cols * rows <= MAX_TILES - 12
        })
        .unwrap_or(0)
}
fn visible(uv: Rect, view: Rect, z: u8, focus: Pos2) -> Vec<(Tile, Rect)> {
    let pixels_per_world = world_width(uv, view);
    let count = (1_u32 << z) as f64;
    let tile_size = pixels_per_world / count;
    let ox = (180. + map::WEST + uv.left() as f64 * map::SPAN) * count / 360.;
    let oy = (180. - map::NORTH + uv.top() as f64 * map::SPAN * 0.625) * count / 360.;
    let mut tiles = vec![];
    for y in oy.floor() as u32..(oy + view.height() as f64 / tile_size).ceil() as u32 {
        for x in ox.floor() as u32..(ox + view.width() as f64 / tile_size).ceil() as u32 {
            let a = view.min
                + vec2(
                    ((x as f64 - ox) * tile_size) as f32,
                    ((y as f64 - oy) * tile_size) as f32,
                );
            tiles.push((
                Tile { z, x, y },
                Rect::from_min_size(a, Vec2::splat(tile_size as f32)),
            ));
        }
    }
    tiles.sort_by(|a, b| {
        a.1.center()
            .distance_sq(focus)
            .total_cmp(&b.1.center().distance_sq(focus))
    });
    tiles
}
fn draw(
    p: &Painter,
    tex: &StreetTexture,
    b: Rect,
    crop: Rect,
    alpha: f32,
    view: Rect,
    backdrop: &mut Option<image::RgbImage>,
) {
    p.image(
        tex.handle.id(),
        b,
        crop,
        Color32::WHITE.gamma_multiply(alpha),
    );
    if let Some(bg) = backdrop.as_mut() {
        let Some(sample) = &tex.thumbnail else {
            return;
        };
        let size = vec2(180., 112.);
        let min = (b.min - view.min) / view.size() * size;
        let max = (b.max - view.min) / view.size() * size;
        for y in min.y.max(0.) as u32..max.y.min(size.y) as u32 {
            for x in min.x.max(0.) as u32..max.x.min(size.x) as u32 {
                let uv = crop.min + (vec2(x as f32, y as f32) - min) / (max - min) * crop.size();
                let pixel =
                    sample.get_pixel(((uv.x * 32.) as u32).min(31), ((uv.y * 32.) as u32).min(31));
                bg.put_pixel(x, y, *pixel);
            }
        }
    }
}
impl Streets {
    pub fn glass(&self, uv: Option<Rect>) -> Option<TextureId> {
        (uv == Some(self.last))
            .then(|| self.blur.as_ref().map(TextureHandle::id))
            .flatten()
    }

    pub fn pause(&mut self) {
        if self.destination != Rect::NOTHING {
            self.disk.clear();
            self.network.clear();
            self.destination = Rect::NOTHING;
        }
    }

    fn receive(&mut self, ctx: &Context, now: f64) -> bool {
        let mut changed = false;
        let mut uploads = 0;
        while let Ok(result) = self.rx.try_recv() {
            let ResultTile {
                tile,
                source,
                image,
                stale,
            } = result;
            match source {
                Source::Disk => self.disk.complete(tile),
                Source::Network => self.network.complete(tile),
            }
            let Some(img) = image else {
                if source == Source::Disk {
                    self.missing.insert(tile);
                } else {
                    self.failed.insert(tile, now + 45.);
                }
                continue;
            };
            self.missing.remove(&tile);
            self.failed.remove(&tile);
            // Refresh expired images without fading to an empty background.
            let loaded = if self.textures.contains_key(&tile) {
                now - 1.
            } else {
                now
            };
            self.textures.insert(
                tile,
                StreetTexture {
                    handle: ctx.load_texture(
                        format!("street-{tile:?}"),
                        img.image,
                        TextureOptions::LINEAR,
                    ),
                    loaded,
                    last_used: now,
                    thumbnail: img.thumbnail,
                    stale,
                },
            );
            changed = true;
            uploads += 1;
            // Limit texture uploads per frame even after returning from another page.
            if uploads == 12 {
                ctx.request_repaint();
                break;
            }
        }
        changed
    }
    pub fn paint(
        &mut self,
        p: &Painter,
        uv: Rect,
        view: Rect,
        destination: Rect,
        focus: Pos2,
        fading_out: bool,
    ) {
        let ctx = p.ctx();
        let now = ctx.input(|i| i.time);
        let z = if fading_out {
            // Keep the current tile grid during the short return to the overview.
            self.pause();
            self.level.min(level(uv, view, ctx.pixels_per_point()) + 1)
        } else {
            level(uv, view, ctx.pixels_per_point())
        };
        let moved = self.last != uv || self.level != z;
        self.level = z;
        self.last = uv;
        if !fading_out && destination != self.destination {
            self.destination = destination;
            self.settled = now + 0.075;
        }
        let changed = self.receive(ctx, now) || moved;
        self.failed.retain(|_, until| *until > now);
        let tiles = visible(uv, view, z, focus);
        let visible_ids: HashSet<_> = tiles.iter().map(|(tile, _)| *tile).collect();
        let mut unavailable = false;
        let mut waiting = false;
        if !fading_out {
            // A download can still be in flight after a pan away and back.
            let network = self.network.0.lock().unwrap();
            self.missing
                .retain(|tile| visible_ids.contains(tile) || network.active.contains(tile));
            drop(network);
            self.disk.schedule(
                ctx,
                tiles
                    .iter()
                    .map(|v| v.0)
                    .filter(|id| !self.textures.contains_key(id) && !self.missing.contains(id)),
                None,
                &self.tx,
                self.classic_glass,
            );
            // Only request visible tiles that will also be visible when the current
            // gesture ends. Never download intermediate levels during a fast zoom.
            let ready =
                now >= self.settled && level(destination, view, ctx.pixels_per_point()) == z;
            let target = (ready && destination != uv).then(|| visible(destination, view, z, focus));

            let mut refresh = false;
            let mut requests = Vec::new();
            for &(tile, _) in &tiles {
                let current = self.textures.get(&tile);
                let failed = self.failed.contains_key(&tile);
                if current.is_none() {
                    unavailable |= failed;
                    waiting |= !failed;
                }
                let needs_fetch =
                    !failed && (self.missing.contains(&tile) || current.is_some_and(|t| t.stale));
                refresh |= needs_fetch;
                if ready
                    && needs_fetch
                    && target
                        .as_ref()
                        .is_none_or(|list| list.iter().any(|(id, _)| *id == tile))
                {
                    requests.push(tile);
                }
            }
            self.network.schedule(
                ctx,
                requests.into_iter(),
                Some(&self.agent),
                &self.tx,
                self.classic_glass,
            );
            if refresh && now < self.settled {
                ctx.request_repaint_after(Duration::from_secs_f64(self.settled - now));
            }
        }
        let mut backdrop = (changed && self.classic_glass)
            .then(|| image::RgbImage::from_pixel(180, 112, image::Rgb([18, 24, 32])));
        // Keep a continuous background under freshly arrived tiles as they fade in.
        if uv.width() <= 1. / 32. {
            p.rect_filled(view, 0, tone().paper);
        }
        let ratio = ctx.pixels_per_point();
        // Snap the entire tile grid together, never each edge independently.
        // Offsetting by a fraction of a pixel keeps linear filtering from
        // averaging neighbouring glyph pixels on a native-resolution tile.
        let grid = tiles
            .iter()
            .find(|(_, rect)| rect.contains(view.center()))
            .and_then(|(id, rect)| {
                ((rect.width() * ratio - 256.).abs() < 0.25).then(|| {
                    let offset = interface::origin(ctx);
                    (
                        *id,
                        ((rect.min.to_vec2() + offset) * ratio).round() - offset * ratio,
                    )
                })
            });
        for (tile, b) in tiles {
            let b = if let Some((origin, start)) = grid {
                let delta = vec2(
                    tile.x as f32 - origin.x as f32,
                    tile.y as f32 - origin.y as f32,
                );
                Rect::from_min_size(
                    ((start + delta * 256.) / ratio).to_pos2(),
                    Vec2::splat(256. / ratio),
                )
            } else {
                b
            };
            // Newly downloaded tiles can arrive after the layer transition finished.
            let fade = self.textures.get(&tile).map_or(0., |tex| {
                let duration =
                    interface::duration(if uv.width() > 1. / 8. { 0.36 } else { 0.15 }) as f64;
                ((now - tex.loaded) / duration).clamp(0., 1.) as f32
            });
            if fade < 1. {
                // Preserve the previous level underneath until all new pixels are opaque.
                let mut key = tile;
                let mut fallback = false;
                while key.z > 7 {
                    key = key.parent();
                    if let Some(tex) = self.textures.get_mut(&key) {
                        tex.last_used = now;
                        let crop = tile.crop(key.z);
                        draw(p, tex, b, crop, 1., view, &mut backdrop);
                        fallback = true;
                        break;
                    }
                }
                if !fallback && uv.width() <= 1. / 32. {
                    let pulse = (interface::travel(
                        now as f32 * 3. * interface::speed() - b.center().x / 240.,
                    ))
                    .sin();
                    let v = (22. + pulse * 3.) as u8;
                    p.rect_filled(
                        b,
                        0,
                        if tone().light {
                            tone().grid
                        } else {
                            Color32::from_rgb(v, v + 7, v + 16)
                        },
                    );
                    p.rect_stroke(b.shrink(0.5), 0, (1., white(8)), StrokeKind::Inside);
                }
                // On zoom-out, use the more detailed children already in memory.
                if tile.z < 19 {
                    for i in 0..4 {
                        let child = Tile {
                            z: tile.z + 1,
                            x: tile.x * 2 + i % 2,
                            y: tile.y * 2 + i / 2,
                        };
                        if let Some(tex) = self.textures.get_mut(&child) {
                            tex.last_used = now;
                            let size = b.size() * 0.5;
                            let min = b.min + vec2((i % 2) as f32, (i / 2) as f32) * size;
                            draw(
                                p,
                                tex,
                                Rect::from_min_size(min, size),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                1.,
                                view,
                                &mut backdrop,
                            );
                        }
                    }
                }
            }
            if let Some(tex) = self.textures.get_mut(&tile) {
                tex.last_used = now;
                if fade < 1. {
                    ctx.request_repaint();
                }
                draw(
                    p,
                    tex,
                    b,
                    r(0., 0., 1., 1.),
                    1. - (1. - fade).powi(2),
                    view,
                    &mut backdrop,
                );
            }
        }
        // Keep spare tiles for reverse pans and adjacent zoom levels. Only
        // large displays need the full 160-tile budget.
        let budget = (visible_ids.len() * 2).clamp(64, MAX_TILES);
        if self.textures.len() > budget {
            let mut oldest: Vec<_> = self
                .textures
                .iter()
                .filter(|(id, _)| !visible_ids.contains(id))
                .map(|(id, t)| (*id, t.last_used))
                .collect();
            oldest.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
            for (id, _) in oldest.into_iter().take(self.textures.len() - budget) {
                self.textures.remove(&id);
            }
        }
        if let Some(bg) = backdrop {
            let blurred = image::imageops::blur(&bg, 2.1);
            let img = ColorImage::from_rgb([180, 112], &blurred);
            if let Some(tex) = &mut self.blur {
                tex.set(img, TextureOptions::LINEAR)
            } else {
                self.blur = Some(ctx.load_texture("glass", img, TextureOptions::LINEAR));
            }
        }
        if let Some(((waiting, unavailable), alpha)) = motion::popup(
            ctx,
            Id::new("street-status"),
            (waiting || unavailable).then_some((waiting, unavailable)),
            0.18,
            0.16,
        ) {
            let mut p = p.clone();
            p.multiply_opacity(alpha);
            let msg = if unavailable {
                "Street tiles unavailable · retrying"
            } else {
                "Loading streets…"
            };
            let rect = r(153., 87., if unavailable { 235. } else { 154. }, 30.);
            p.rect_filled(rect, 10, tone().surface);
            center(&p, rect.center(), msg, 12., tone().mute);
            if waiting && !interface::options().reduced {
                let dx = (rect.width() - 50.)
                    * (0.5 + 0.5 * (now as f32 * 4. * interface::speed()).sin());
                p.rect_filled(
                    r(rect.left() + 10. + dx, rect.bottom() - 2., 30., 2.),
                    1,
                    tone().a,
                );
            }
            ctx.request_repaint_after(Duration::from_millis(if waiting { 90 } else { 5000 }));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "release-mode simulated pan, no network"]
    fn pan_resource_profile() {
        let ctx = Context::default();
        let mut layer = Streets::default();
        layer.network.0.lock().unwrap().workers = 3;
        layer.disk.0.lock().unwrap().workers = 2;
        let view = r(0., 0., 1440., 900.);
        let focus = view.center();
        let start =
            Rect::from_center_size(map::location_uv(Location::City(1)), Vec2::splat(1. / 2400.));
        let z = level(start, view, 1.);
        let handle = ctx.load_texture(
            "fixture",
            ColorImage::new([256, 256], tone().a),
            TextureOptions::LINEAR,
        );
        for (id, _) in visible(start, view, z, focus) {
            layer.textures.insert(
                id,
                StreetTexture {
                    handle: handle.clone(),
                    loaded: 0.,
                    last_used: 0.,
                    stale: false,
                    thumbnail: None,
                },
            );
        }
        let mut samples = Vec::new();
        for frame in 0..121 {
            let uv = start.translate(vec2(frame as f32 * 0.0000002, 0.));
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(view),
                    time: Some(5. + frame as f64 / 60.),
                    ..Default::default()
                },
                |ctx| {
                    let p = ctx.layer_painter(LayerId::background());
                    let now = std::time::Instant::now();
                    layer.paint(&p, uv, view, uv, focus, false);
                    samples.push(now.elapsed().as_secs_f64() * 1000000.);
                },
            );
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "Atlas street paint CPU median {:.1} us p95 {:.1} us",
            samples[60], samples[114]
        );
    }

    #[test]
    fn rapid_zoom_prioritizes_focus_and_cancels_obsolete_jobs() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut layer = Streets::default();
        // Simulate busy workers so the test controls completions without disk or HTTP.
        layer.network.0.lock().unwrap().workers = 3;
        layer.disk.0.lock().unwrap().workers = 2;
        let view = r(0., 0., 1440., 900.);
        let focus = pos2(1100., 150.);
        let center = map::location_uv(Location::City(1));
        let window = |zoom: f32| Rect::from_center_size(center, Vec2::splat(1. / zoom));
        let destination = window(2400.);
        let paint = |layer: &mut Streets, now, uv, target| {
            let _ = ctx.run(
                RawInput {
                    time: Some(now),
                    screen_rect: Some(view),
                    ..Default::default()
                },
                |ctx| {
                    layer.paint(
                        &ctx.layer_painter(LayerId::background()),
                        uv,
                        view,
                        target,
                        focus,
                        false,
                    );
                },
            );
        };
        let misses = |uv| {
            visible(uv, view, level(uv, view, 1.), focus)
                .into_iter()
                .map(|v| v.0)
        };
        layer.missing.extend(misses(window(600.)));
        paint(&mut layer, 1., window(600.), destination);
        paint(&mut layer, 1.1, window(600.), destination);
        assert!(layer.network.0.lock().unwrap().jobs.is_empty());
        let first = misses(destination).next().unwrap();
        layer.missing.extend(misses(destination));
        paint(&mut layer, 1.2, destination, destination);
        assert_eq!(layer.network.0.lock().unwrap().take(), Some(first));
        paint(&mut layer, 1.3, destination, destination);
        assert!(!layer.network.0.lock().unwrap().jobs.contains(&first));
        let far = destination.translate(vec2(0.01, 0.));
        paint(&mut layer, 1.31, far, far);
        assert!(layer.network.0.lock().unwrap().jobs.is_empty());
        assert!(!layer.disk.0.lock().unwrap().jobs.is_empty());
        paint(&mut layer, 1.32, destination, destination);
        assert!(!layer.disk.0.lock().unwrap().jobs.contains(&first));
        assert!(layer.network.0.lock().unwrap().jobs.is_empty());
        layer.pause();
        assert!(layer.disk.0.lock().unwrap().jobs.is_empty());
    }

    #[test]
    fn expired_tile_survives_failed_refresh() {
        let ctx = Context::default();
        let mut layer = Streets::default();
        let tile = Tile {
            z: 12,
            x: 11,
            y: 14,
        };
        assert_eq!(tile.crop(11), r(0.5, 0., 0.5, 0.5));
        let image = Prepared::new(ColorImage::new([256, 256], tone().a), true);
        assert_eq!(
            image.thumbnail.as_ref().unwrap().get_pixel(0, 0).0,
            [tone().a.r(), tone().a.g(), tone().a.b()]
        );
        layer
            .tx
            .send(ResultTile {
                tile,
                source: Source::Disk,
                image: Some(image),
                stale: true,
            })
            .unwrap();
        assert!(layer.receive(&ctx, 1.));
        let old = layer.textures[&tile].handle.id();
        layer
            .tx
            .send(ResultTile {
                tile,
                source: Source::Network,
                image: None,
                stale: false,
            })
            .unwrap();
        assert!(!layer.receive(&ctx, 2.));
        assert_eq!(layer.textures[&tile].handle.id(), old);
        assert!(layer.textures[&tile].stale);
        assert!(layer.failed[&tile] > 2.);
    }

    #[test]
    fn physical_pixel_detail_and_cache_budget() {
        let center = map::location_uv(Location::City(1));
        let uv = Rect::from_center_size(center, Vec2::splat(1. / 2400.));
        let view = r(0., 0., 1440., 900.);
        assert_eq!(level(uv, view, 1.), 17);
        assert_eq!(level(uv, view, 1.5), 18);
        let window = r(0., 0., 1919. * 900. / 1056., 900.);
        assert_eq!(level(uv, window, 1056. / 900.), 18);
        for ppp in [0.75, 1., 1.25, 1.5, 2., 3., 4.] {
            for zoom in [3.5, 55., 800., 2400., 4512., 7400., 9000.] {
                let uv = Rect::from_center_size(center, Vec2::splat(1. / zoom));
                let z = level(uv, window, ppp);
                assert!(z <= 19);
                let tiles = visible(uv, window, z, window.center());
                assert!(tiles.len() < MAX_TILES);
                assert!(tiles.iter().any(|(_, b)| b.contains(window.center())));
            }
        }
    }
    #[test]
    fn coverage_and_alignment() {
        let mid = map::location_uv(Location::City(0));
        for factor in [4., 50., 1000., 9000.] {
            let uv = Rect::from_center_size(mid, Vec2::splat(1. / factor));
            let view = r(0., 0., 1440., 900.);
            let tiles = visible(uv, view, level(uv, view, 1.), view.center());
            for pt in [view.center(), view.left_top(), view.right_bottom()] {
                assert!(tiles.iter().any(|(_, b)| b.contains(pt)));
            }
            let (id, b) = tiles
                .iter()
                .find(|(_, b)| b.contains(view.center()))
                .unwrap();
            let n = (1u32 << id.z) as f64;
            let lon = (id.x as f64 + ((720. - b.left()) / b.width()) as f64) * 360. / n - 180.;
            assert!((lon - 30.5234).abs() < 0.00001);
            if factor > 8000. {
                assert_eq!(id.z, 19);
            }
        }
    }
}
