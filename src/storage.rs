use super::*;
use atlas::end;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Default, Clone, Serialize, Deserialize)]
struct Config {
    export: Option<PathBuf>,
    last: Option<NaiveDate>,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Backup {
    format: String,
    version: u32,
    saved: Vec<library::Item>,
    preferences: locale::Preferences,
    palette: String,
    export: Option<PathBuf>,
}
#[derive(Default, Clone, Copy)]
struct Usage {
    tiles: u64,
    climate: u64,
    saved: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Cache {
    Map,
    Climate,
}
pub(super) enum Operation {
    Clear(Cache),
    Restore(Box<Backup>),
}
enum Action {
    Choose,
    Backup,
    Restore,
}
#[derive(Default)]
pub struct Storage {
    config: Config,
    usage: Option<Usage>,
    job: Option<Receiver<io::Result<Usage>>>,
    clearing: Option<Cache>,
    refreshed: Option<Instant>,
    failed: bool,
    action: Option<Action>,
}
fn tile(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else {
        return false;
    };
    let mut parts = stem.split('-');
    (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok())
    }) && parts.next().is_none()
}
fn scan(dir: &Path, clear: Option<Cache>) -> io::Result<Usage> {
    let mut usage = Usage {
        climate: data::cache::usage(dir, clear == Some(Cache::Climate))?,
        ..Default::default()
    };
    match fs::metadata(dir.join("saved.json")) {
        Ok(m) => usage.saved = m.len(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let osm = dir.join("osm");
    match fs::symlink_metadata(&osm) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(usage),
        Err(e) => return Err(e),
        Ok(m) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x400 != 0 {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            if !m.is_dir() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
    }
    for file in fs::read_dir(osm)? {
        let f = file?;
        if !f.file_name().to_str().is_some_and(tile) || !f.file_type()?.is_file() {
            continue;
        }
        if clear == Some(Cache::Map) {
            fs::remove_file(f.path())?;
        } else {
            usage.tiles += f.metadata()?.len();
        }
    }
    Ok(usage)
}
pub(super) fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!(
        "uce-{}-{}.tmp",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let mut f = fs::File::create_new(&tmp)?;
    let written = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    let result = written.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
const MAX_BACKUP: u64 = 128 * 1024 * 1024;
const INVALID: &str = "Invalid or unsupported UCE backup.";
fn storage_issue(label: &'static str, error: io::Error) -> String {
    failure::log(label, error.kind());
    tr(label).into()
}

fn decode(bytes: &[u8]) -> Result<Backup, String> {
    let b: Backup = serde_json::from_slice(bytes).map_err(|_| tr(INVALID))?;
    let p = b.preferences;
    let mut checked = p;
    checked.map.validate();
    checked.interface.validate();
    if b.format != "UCE Atlas"
        || b.version != 1
        || !b.saved.iter().all(library::Item::valid)
        || p != checked
        || p.language > 2
        || p.date > 3
        || p.decimal > 2
        || !p.units.valid()
        || p.custom_units.is_some_and(|u| !u.valid())
        || (b.palette != "System" && !THEMES.iter().any(|t| t.name == b.palette))
        || b.export
            .as_ref()
            .is_some_and(|d| !d.is_absolute() || d.to_string_lossy().contains(char::from(0)))
    {
        return Err(tr(INVALID).into());
    }
    Ok(b)
}
// Keep all originals until every replacement has succeeded.
fn install(dir: &Path, b: &Backup, config: &Config) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let files = [
        ("saved.json", serde_json::to_vec(&b.saved)?),
        ("locale.json", serde_json::to_vec(&b.preferences)?),
        ("storage.json", serde_json::to_vec(config)?),
        ("palette.txt", b.palette.as_bytes().to_vec()),
    ];
    let mut originals = vec![];
    for (name, _) in &files {
        let path = dir.join(name);
        let old = match fs::read(&path) {
            Ok(v) => Some(v),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        originals.push((path, old));
    }
    for (i, (_, data)) in files.iter().enumerate() {
        if let Err(e) = atomic(&originals[i].0, data) {
            for (path, old) in originals[..i].iter().rev() {
                match old {
                    Some(v) => atomic(path, v)?,
                    None => fs::remove_file(path)?,
                }
            }
            return Err(e);
        }
    }
    Ok(())
}
impl Storage {
    pub fn load() -> Self {
        let mut s = Self::default();
        if !cfg!(any(test, feature = "proof")) {
            s.config = fs::read(library::dir().join("storage.json"))
                .ok()
                .and_then(|v| serde_json::from_slice(&v).ok())
                .unwrap_or_default();
        }
        s
    }
    pub fn folder(&self) -> PathBuf {
        static DEFAULT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        self.config.export.clone().unwrap_or_else(|| {
            DEFAULT
                .get_or_init(|| files::documents().unwrap_or_else(library::dir).join("UCE"))
                .clone()
        })
    }
    fn persist(&mut self, c: Config) -> Result<(), String> {
        let dir = library::dir();
        fs::create_dir_all(&dir)
            .and_then(|_| atomic(&dir.join("storage.json"), &serde_json::to_vec(&c)?))
            .map_err(|e| storage_issue("Could not save settings", e))?;
        self.config = c;
        Ok(())
    }
    fn start(&mut self, ctx: &Context, clear: Option<Cache>) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.clearing = clear;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if clear == Some(Cache::Map) {
                streets::invalidate_downloads();
            }
            let _ = tx.send(scan(&library::dir(), clear));
            ctx.request_repaint();
        });
    }
}
impl State {
    pub fn storage_update(&mut self, ctx: &Context) {
        let s = &mut self.storage;
        let active = self.page == Page::Settings && self.atlas.tab == atlas::SettingsTab::Storage;
        // Keep the completion notice queued while another dialog owns the screen.
        if s.clearing.is_some() && self.message.is_some() {
            return;
        }
        if let Some(rx) = &s.job {
            let result = match rx.try_recv() {
                Ok(v) => v,
                Err(TryRecvError::Empty) => return,
                Err(_) => Err(io::ErrorKind::Interrupted.into()),
            };
            s.job = None;
            s.refreshed = Some(Instant::now());
            s.failed = result.is_err();
            s.usage = result.ok();
            if let Some(cache) = s.clearing.take() {
                let climate = cache == Cache::Climate;
                self.message = Some(if s.failed {
                    Notice::StorageError(
                        tr(if climate {
                            "Could not clear the climate cache."
                        } else {
                            "Could not clear the map cache."
                        })
                        .into(),
                    )
                } else {
                    Notice::Info(if climate {
                        "Climate cache cleared."
                    } else {
                        "Map cache cleared."
                    })
                });
            }
        }
        if !active {
            s.refreshed = None;
            return;
        }
        if !cfg!(any(test, feature = "proof"))
            && s.refreshed
                .is_none_or(|v| v.elapsed() >= Duration::from_secs(10))
        {
            s.start(ctx, None);
        }
        ctx.request_repaint_after(Duration::from_secs(10));
    }
    pub fn storage_confirm(&mut self, ctx: &Context, operation: Operation) {
        let s = &mut self.storage;
        if let Operation::Restore(b) = operation {
            let config = Config {
                export: b.export.clone(),
                last: s.config.last,
            };
            if let Err(e) = install(&library::dir(), &b, &config) {
                self.message = Some(Failure::write("Backup restore failed", &e, None));
                return;
            }
            self.library = Default::default();
            self.library.items = b.saved;
            s.config = config;
            s.job = None;
            s.refreshed = None;
            locale::set(b.preferences);
            self.atlas.pending_locale = None;
            self.atlas.preview = None;
            self.atlas.restore_view = b.preferences.map.position;
            self.atlas.follow_system = b.palette == "System";
            self.atlas.next = THEMES.iter().position(|t| t.name == b.palette);
            self.message = Some(Notice::Info("Backup restored."));
        } else if let Operation::Clear(cache) = operation {
            if cache == Cache::Map {
                self.streets.pause();
                self.streets = Default::default();
            }
            s.start(ctx, Some(cache));
        }
        ctx.request_repaint();
    }
    pub fn storage_dialog(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let Some(action) = self.storage.action.take() else {
            return;
        };
        if let Err(e) = self.storage_action(frame, action) {
            self.message = Some(Notice::StorageError(e));
        }
        ctx.request_repaint();
    }
    fn storage_action(&mut self, frame: &eframe::Frame, action: Action) -> Result<(), String> {
        let s = &mut self.storage;
        match action {
            Action::Choose => {
                if let Some(dir) = files::folder_dialog(frame, &s.folder())? {
                    s.persist(Config {
                        export: Some(dir),
                        ..s.config.clone()
                    })?;
                }
            }
            Action::Backup => {
                if self.library.readonly {
                    return Err(tr("Cannot read saved.json. Existing file preserved.").into());
                }
                let Some(path) = files::backup_dialog(frame, false)? else {
                    return Ok(());
                };
                if !path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("ucebackup"))
                {
                    return Err(tr("Use the .ucebackup extension.").into());
                }
                let mut prefs = locale::prefs();
                if prefs.map.remember {
                    prefs.map.position = self
                        .atlas
                        .restore_view
                        .or_else(|| self.camera.bookmark(self.compact));
                }
                let backup = Backup {
                    format: "UCE Atlas".into(),
                    version: 1,
                    saved: self.library.items.clone(),
                    preferences: prefs,
                    palette: if self.atlas.follow_system {
                        "System"
                    } else {
                        THEMES[palette()].name
                    }
                    .into(),
                    export: s.config.export.clone(),
                };
                let bytes = serde_json::to_vec(&backup).map_err(|e| {
                    storage_issue(
                        "Could not create the backup. Check the folder and available space.",
                        e.into(),
                    )
                })?;
                if bytes.len() as u64 > MAX_BACKUP {
                    return Err(tr("Backup exceeds 128 MB.").into());
                }
                atomic(&path, &bytes).map_err(|e| {
                    storage_issue(
                        "Could not create the backup. Check the folder and available space.",
                        e,
                    )
                })?;
                s.persist(Config {
                    last: Some(chrono::Local::now().date_naive()),
                    ..s.config.clone()
                })?;
                self.message = Some(Notice::Info("Backup created."));
            }
            Action::Restore => {
                let Some(path) = files::backup_dialog(frame, true)? else {
                    return Ok(());
                };
                let mut data = Vec::new();
                use io::Read;
                let file = fs::File::open(path).map_err(|e| {
                    storage_issue(
                        "Cannot read the backup. Check file permissions or choose another file.",
                        e,
                    )
                })?;
                file.take(MAX_BACKUP + 1)
                    .read_to_end(&mut data)
                    .map_err(|e| storage_issue("Cannot read the backup. Check file permissions or choose another file.", e))?;
                if data.len() as u64 > MAX_BACKUP {
                    return Err(tr(INVALID).into());
                }
                let backup = decode(&data)?;
                let detail = locale::msg(
                    "Replace saved locations, studies and preferences with this backup? Saved entries: {0}.",
                    &[&backup.saved.len().to_string()],
                );

                self.message = Some(Notice::Confirm {
                    operation: Operation::Restore(Box::new(backup)),
                    title: "Restore backup?",
                    detail,
                    button: "Restore",
                    accepted: false,
                });
            }
        }
        Ok(())
    }
}
fn amount(v: u64) -> String {
    let mut n = v as f64;
    let mut unit = 0;
    while n >= 1024. && unit < 3 {
        n /= 1024.;
        unit += 1;
    }
    let label = tr(["B", "KB", "MB", "GB"][unit]);
    let number = if unit == 0 {
        v.to_string()
    } else {
        locale::number(format!("{n:.1}"))
    };
    format!("{number} {label}")
}
fn disabled(c: &Canvas, b: Rect, label: &str) {
    let t = tone();
    c.p.rect(
        b,
        7,
        t.grid.gamma_multiply(0.18),
        (1., t.grid),
        StrokeKind::Inside,
    );
    center(&c.p, b.center(), label, 13., t.mute.gamma_multiply(0.68));
}
fn folder_icon(p: &Painter, pt: Pos2) {
    let at = |x, y| pt + vec2(x, y);
    p.add(Shape::closed_line(
        vec![
            at(-8., -6.),
            at(-2., -6.),
            at(0., -4.),
            at(8., -4.),
            at(8., 6.),
            at(-8., 6.),
        ],
        (1.4, tone().mute),
    ));
    p.line_segment([at(-8., -1.), at(8., -1.)], (1.4, tone().mute));
}
impl State {
    pub fn storage_page(&mut self, ui: &mut Ui, c: &Canvas, x: f32, right: f32, footer: f32) {
        let p = &c.p;
        let t = tone();
        let mut fx = Motion::new(self, p);
        let s = &mut self.storage;
        let width = (right - x - 74.) * 0.57;
        let edge = x + width;
        let start = edge + 74.;
        let w = right - start;
        let (studies, locations) = self.library.counts();
        let fallback = if s.failed { "—" } else { "…" };
        let u = s.usage.unwrap_or_default();
        let available = s.usage.is_some();
        let value = |v| {
            if available {
                amount(v)
            } else {
                fallback.to_owned()
            }
        };
        let pad = interface::density() * 4.;
        fx.panel(0., vec2(0., 5.));
        text(p, x, 205., "Cache management", 17., t.ink);
        text(p, x, 249., "Map cache", 15., t.ink);
        end(p, edge, 249., value(u.tiles), 14., t.mute);
        let clear = r(x, 273., width, 40.);
        if u.tiles > 0 && s.clearing.is_none() {
            if c.button(ui, clear, None, "Clear map cache", Kind::Normal) {
                self.message = Some(Notice::Confirm {
                    operation: Operation::Clear(Cache::Map),
                    title: "Clear map cache?",
                    detail: locale::msg(
                        "This will free up {0}. Map tiles will download again when needed. Saved studies and locations will stay on this device.",
                        &[&amount(u.tiles)],
                    ),
                    button: "Clear cache",
                    accepted: false,
                });
            }
        } else {
            disabled(
                c,
                clear,
                if s.clearing == Some(Cache::Map) {
                    "Clearing…"
                } else {
                    "Clear map cache"
                },
            );
        }
        text(p, x, 349. + pad, "Climate data cache", 15., t.ink);
        end(p, edge, 349. + pad, value(u.climate), 14., t.mute);
        let clear = r(x, 373. + pad, width, 40.);
        if u.climate > 0 && s.clearing.is_none() {
            if c.button(ui, clear, None, "Clear climate cache", Kind::Normal) {
                self.message = Some(Notice::Confirm {
                    operation: Operation::Clear(Cache::Climate),
                    title: "Clear climate cache?",
                    detail: locale::msg(
                        "Free up {0}? Offline copies of NASA POWER data will be removed. Saved studies and locations will stay on this device.",
                        &[&amount(u.climate)],
                    ),
                    button: "Clear cache",
                    accepted: false,
                });
            }
        } else {
            disabled(
                c,
                clear,
                if s.clearing == Some(Cache::Climate) {
                    "Clearing…"
                } else {
                    "Clear climate cache"
                },
            );
        }
        line(p, x, 447. + pad, width);
        text(p, x, 482. + pad, "Export folder", 17., t.ink);
        let dir = s.folder();
        let field = r(x, 509. + pad, width - 144., 40.);
        let response = hit(ui, field);
        p.rect(
            field,
            7,
            t.paper,
            (1., if response.hovered() { t.tab } else { t.edge }),
            StrokeKind::Inside,
        );
        folder_icon(p, field.left_center() + vec2(21., 0.));
        let full = dir.display().to_string();
        let mut label = full.clone();
        if p.layout_no_wrap(label.clone(), font(13.), t.ink).size().x > field.width() - 60. {
            let mut tail = String::new();
            for ch in full.chars().rev() {
                tail.insert(0, ch);
                let candidate = format!("…{tail}");
                if p.layout_no_wrap(candidate.clone(), font(13.), t.ink)
                    .size()
                    .x
                    > field.width() - 60.
                {
                    break;
                }
                label = candidate;
            }
        }
        text(p, x + 42., field.center().y, label, 13., t.ink);
        hover_hint(ui, &response, &full);
        if response.clicked() && (fs::create_dir_all(&dir).is_err() || !files::open_folder(&dir)) {
            self.message = Some(Notice::StorageError(tr("Cannot open folder.").into()));
        }
        if c.button(
            ui,
            r(edge - 132., field.top(), 132., 40.),
            None,
            "Browse…",
            Kind::Normal,
        ) {
            s.action = Some(Action::Choose);
        }
        text(
            p,
            x,
            574. + pad,
            "CSV exports start here. Click the path to open it.",
            13.,
            t.mute,
        );
        line(p, x, 606. + pad, width);
        text(p, x, 643. + pad, "Backup", 17., t.ink);
        let half = (width - 12.) / 2.;
        if c.button(
            ui,
            r(x, 672. + pad, half, 40.),
            None,
            "Create backup",
            Kind::Normal,
        ) {
            s.action = Some(Action::Backup);
        }
        if c.button(
            ui,
            r(edge - half, 672. + pad, half, 40.),
            Some(12),
            "Restore",
            Kind::Normal,
        ) {
            s.action = Some(Action::Restore);
        }
        let date = s
            .config
            .last
            .map(locale::date)
            .unwrap_or_else(|| tr("Never").into());
        text(
            p,
            x,
            742. + pad,
            locale::msg("Last backup: {0}", &[&date]),
            13.,
            t.mute,
        );
        fx.panel(45., vec2(5., 0.));
        p.vline(edge + 37., 191. ..=footer - 75., (1., t.grid));
        text(p, start, 205., "Storage overview", 17., t.ink);

        let anim = |key: &str, target: u64| {
            if interface::options().reduced {
                target
            } else {
                ui.ctx().animate_value_with_time(
                    Id::new(key),
                    target as f32,
                    interface::duration(0.42),
                ) as u64
            }
        };
        let map = anim("storage-map", u.tiles);
        let saved = anim("storage-library", u.saved);
        let climate = anim("storage-climate", u.climate);
        let total = map + saved + climate;
        text(p, start, 272., value(total), 38., t.ink);
        text(
            p,
            start,
            313.,
            if s.failed {
                "Cannot read local storage."
            } else {
                "Caches and saved library"
            },
            14.,
            t.mute,
        );
        let bar = r(start, 350., w, 13.);
        p.rect_filled(bar, 6, t.grid);
        if total > 0 {
            let split = start + w * map as f32 / total as f32;
            let next = start + w * (map + climate) as f32 / total as f32;
            for (l, h, col) in [
                (start, split, t.tab),
                (split, next, t.cold),
                (next, right, success()),
            ] {
                if h > l {
                    p.with_clip_rect(r(l, bar.top(), h - l, bar.height()))
                        .rect_filled(bar, 6, col);
                }
            }
        }
        for (i, (name, col, v)) in [
            ("Map cache", t.tab, value(u.tiles)),
            ("Climate data cache", t.cold, value(u.climate)),
            ("Saved library", success(), value(u.saved)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 405. + i as f32 * (43. + pad);
            p.circle_filled(pos2(start + 5., y), 4.5, col);
            text(p, start + 22., y, name, 14., t.mute);
            end(p, right, y, v, 14., t.ink);
        }
        line(p, start, 536., w);
        for (i, (name, n)) in [("Saved studies", studies), ("Saved locations", locations)]
            .into_iter()
            .enumerate()
        {
            let y = 578. + i as f32 * (43. + pad);
            text(p, start, y, name, 14., t.mute);
            end(
                p,
                right,
                y,
                if self.library.readonly {
                    "—".to_owned()
                } else {
                    n.to_string()
                },
                15.,
                t.ink,
            );
        }
        if c.button(
            ui,
            r(start, 672. + pad, w, 40.),
            Some(24),
            "Open data folder",
            Kind::Normal,
        ) {
            let root = library::dir();
            if fs::create_dir_all(&root).is_err() || !files::open_folder(&root) {
                self.message = Some(Notice::StorageError(tr("Cannot open folder.").into()));
            }
        }
        fx.panel(95., vec2(0., 4.));
        line(p, x, footer - 43., right - x);
        text(
            p,
            x,
            footer,
            "Resetting only changes the export folder.",
            14.,
            t.mute,
        );
        if c.button(
            ui,
            r(right - 284., footer - 20., 284., 40.),
            Some(12),
            "Reset defaults",
            Kind::Normal,
        ) && let Err(e) = s.persist(Config {
            export: None,
            ..s.config.clone()
        }) {
            self.message = Some(Notice::StorageError(e));
        }
    }
}

#[cfg(feature = "proof")]
impl Storage {
    pub fn sample(&mut self, empty: bool) {
        self.usage = Some(if empty {
            Usage::default()
        } else {
            Usage {
                tiles: 2400000,
                climate: 900000,
                saved: 140000,
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uce-storage-{}-{}-{:?}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn empty_cache_is_inert_and_clear_can_be_cancelled() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        app.state.page = Page::Settings;
        app.state.atlas.tab = atlas::SettingsTab::Storage;
        app.state.storage.usage = Some(Usage {
            tiles: 4096,
            climate: 0,
            saved: 512,
        });
        let mut time = 0.;
        let mut frame = |app: &mut Explorer, events| {
            time += 0.25;
            let input = RawInput {
                time: Some(time),
                events,
                screen_rect: Some(r(0., 0., 1440., 942.)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.frame(ctx));
        };
        for _ in 0..4 {
            frame(&mut app, vec![]);
        }
        for (y, modal) in [(435., false), (335., true)] {
            let pos = pos2(400., y);
            frame(&mut app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            for _ in 0..3 {
                frame(&mut app, vec![]);
            }
            assert_eq!(
                matches!(
                    app.state.message,
                    Some(Notice::Confirm {
                        accepted: false,
                        ..
                    })
                ),
                modal
            );
            assert!(app.state.storage.job.is_none());
        }
        frame(
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        assert!(app.state.message.is_none());
        assert!(app.state.storage.job.is_none());
        assert_eq!(app.state.storage.usage.unwrap().tiles, 4096);
    }
    #[test]
    fn scan_and_clear_only_tiles() {
        let root = sandbox();
        let osm = root.join("osm");
        fs::create_dir(&osm).unwrap();
        fs::write(osm.join("12-2251-1124.png"), b"tile").unwrap();
        fs::write(osm.join("other.png"), b"keep").unwrap();
        fs::write(root.join("saved.json"), b"[]").unwrap();
        let u = scan(&root, None).unwrap();
        assert_eq!((u.tiles, u.saved), (4, 2));
        scan(&root, Some(Cache::Map)).unwrap();
        assert_eq!(scan(&root, None).unwrap().tiles, 0);
        assert_eq!(fs::read(osm.join("other.png")).unwrap(), b"keep");
        assert_eq!(fs::read(root.join("saved.json")).unwrap(), b"[]");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn backup_round_trip_and_bad_data() {
        let root = sandbox();
        let q = data::example().query;
        let saved:library::Item=serde_json::from_value(serde_json::json!({
            "page":Page::Explore,"q":q,"location":true,"metric":1,"aggregation":0,
            "base":[1991,2020],"years":[2006,2025],"season":0,"date":"21.01.2026","preview":[[1.,2.]]
        })).unwrap();
        let mut b = Backup {
            format: "UCE Atlas".into(),
            version: 1,
            saved: vec![saved],
            preferences: locale::Preferences {
                language: 2,
                ..Default::default()
            },
            palette: THEMES[1].name.into(),
            export: Some(root.clone()),
        };
        let path = root.join("Клімат.ucebackup");
        atomic(&path, &serde_json::to_vec(&b).unwrap()).unwrap();
        let restored = decode(&fs::read(path).unwrap()).unwrap();
        let config = Config {
            export: restored.export.clone(),
            last: None,
        };
        fs::write(root.join("saved.json"), b"[]").unwrap();
        install(&root, &restored, &config).unwrap();
        assert_eq!(
            fs::read(root.join("saved.json")).unwrap(),
            serde_json::to_vec(&b.saved).unwrap()
        );
        assert_eq!(
            fs::read_to_string(root.join("palette.txt")).unwrap(),
            b.palette
        );
        assert_eq!(
            fs::read(root.join("locale.json")).unwrap(),
            serde_json::to_vec(&b.preferences).unwrap()
        );
        let stored: Config =
            serde_json::from_slice(&fs::read(root.join("storage.json")).unwrap()).unwrap();
        assert_eq!(stored.export, b.export);
        b.preferences.interface.scale = 99;
        assert!(decode(&serde_json::to_vec(&b).unwrap()).is_err());
        b.preferences.interface.scale = 1;
        b.version = 99;
        assert!(decode(&serde_json::to_vec(&b).unwrap()).is_err());
        assert!(decode(b"{}").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn failed_install_leaves_original_data() {
        let root = sandbox();
        fs::write(root.join("saved.json"), b"original").unwrap();
        fs::create_dir(root.join("palette.txt")).unwrap();
        let b = Backup {
            format: "UCE Atlas".into(),
            version: 1,
            saved: vec![],
            preferences: Default::default(),
            palette: "System".into(),
            export: None,
        };
        assert!(install(&root, &b, &Config::default()).is_err());
        assert_eq!(fs::read(root.join("saved.json")).unwrap(), b"original");
        fs::remove_dir_all(root).unwrap();
    }
}
