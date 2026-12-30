use super::*;
use chrono::{DateTime, Local, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    time::{Duration, Instant},
};

const REPO: &str = env!("CARGO_PKG_REPOSITORY");
const DAY: i64 = 86400;
const LIVE: bool = !cfg!(any(test, feature = "proof"));

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Serialize, Deserialize, Debug)]
struct Release {
    tag: String,
    setup: bool,
}
impl Release {
    fn version(&self) -> Option<Version> {
        let v = Version::parse(self.tag.strip_prefix('v').unwrap_or(&self.tag)).ok()?;
        (v.pre.is_empty() && self.tag.len() <= 64).then_some(v)
    }
    fn newer(&self) -> bool {
        self.version().is_some_and(|v| {
            v.cmp_precedence(&Version::parse(env!("CARGO_PKG_VERSION")).unwrap())
                .is_gt()
        })
    }
    fn page(&self) -> String {
        format!("{REPO}/releases/tag/{}", self.tag)
    }
    fn download(&self, name: &str) -> String {
        format!("{REPO}/releases/download/{}/{name}", self.tag)
    }
    fn installer(&self) -> Option<String> {
        if !self.setup || !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            return None;
        }
        Some(self.download(&installer_name(&self.version()?)))
    }
}
fn installer_name(v: &Version) -> String {
    format!("UCE-Atlas-{v}-Windows-x64-Setup.exe")
}
const INVALID: &str = "Could not read the release version.";
const NONE: &str = "No stable release found.";
const UNAVAILABLE: &str = "GitHub is unavailable. Try again later.";
type Check = Result<Release, &'static str>;
fn parse(reader: impl Read) -> Check {
    let raw: GithubRelease = serde_json::from_reader(reader).map_err(|_| INVALID)?;
    if raw.draft || raw.prerelease {
        return Err(NONE);
    }
    let mut rel = Release {
        tag: raw.tag_name,
        setup: false,
    };
    let name = installer_name(&rel.version().ok_or(INVALID)?);
    rel.setup = raw
        .assets
        .iter()
        .any(|a| a.name == name && a.browser_download_url == rel.download(&name));
    Ok(rel)
}
fn fetch() -> Check {
    let slug = REPO.strip_prefix("https://github.com/").ok_or(INVALID)?;
    let res = ureq::get(&format!(
        "https://api.github.com/repos/{slug}/releases/latest"
    ))
    .timeout(Duration::from_secs(10))
    .set(
        "User-Agent",
        concat!("UCE-Atlas/", env!("CARGO_PKG_VERSION")),
    )
    .set("Accept", "application/vnd.github+json")
    .call()
    .map_err(|err| match err {
        ureq::Error::Status(404, _) => NONE,
        ureq::Error::Status(403 | 429, _) => "GitHub request limit reached. Try again later.",
        ureq::Error::Transport(e) if e.to_string().to_lowercase().contains("timed out") => {
            "The update check timed out."
        }
        ureq::Error::Transport(_) => "Cannot connect to GitHub. Check your connection.",
        _ => UNAVAILABLE,
    })?;
    parse(res.into_reader().take(2 * 1024 * 1024))
}
#[derive(Serialize, Deserialize)]
struct Preferences {
    automatic: bool,
    last_attempt: Option<i64>,
    last_checked: Option<i64>,
    latest: Option<Release>,
    remind_after: Option<i64>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            automatic: true,
            last_attempt: None,
            last_checked: None,
            latest: None,
            remind_after: None,
        }
    }
}
impl Preferences {
    fn due(&self, now: i64) -> bool {
        self.automatic
            && self
                .last_attempt
                .is_none_or(|t| t > now || now.saturating_sub(t) >= DAY)
    }
    fn save(&self) -> bool {
        if !LIVE {
            return true;
        }
        let dir = library::dir();
        fs::create_dir_all(&dir)
            .and_then(|_| {
                storage::atomic(&dir.join("updates.json"), &serde_json::to_vec_pretty(self)?)
            })
            .is_ok()
    }
}
pub(super) struct Updates {
    prefs: Preferences,
    after: Instant,
    pending: Option<Receiver<Check>>,
    error: Option<&'static str>,
    show: bool,
    unsaved: bool,
}
impl Updates {
    pub fn load() -> Self {
        let prefs = LIVE
            .then(|| fs::read(library::dir().join("updates.json")).ok())
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self::from_prefs(prefs)
    }
    fn from_prefs(prefs: Preferences) -> Self {
        // An unsuccessful check advances last_attempt only. Do not claim
        // the installed version is current after restarting offline.
        let failed = prefs.last_attempt > prefs.last_checked;
        Self {
            prefs,
            after: Instant::now() + Duration::from_secs(5),
            pending: None,
            error: failed.then_some("The last update check failed. Try again."),
            show: false,
            unsaved: false,
        }
    }
    fn save(&mut self) {
        self.unsaved = !self.prefs.save();
    }
    fn newer(&self) -> Option<&Release> {
        self.prefs.latest.as_ref().filter(|r| r.newer())
    }
    pub fn available(&self) -> bool {
        self.newer().is_some()
    }
    fn start(&mut self, ctx: &Context) {
        if !LIVE || self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }
    fn finish(&mut self, result: Check, now: i64) {
        self.prefs.last_attempt = Some(now);
        match result {
            Ok(rel) => {
                if self.prefs.latest.as_ref().map(|r| &r.tag) != Some(&rel.tag) {
                    self.prefs.remind_after = None;
                }
                self.prefs.latest = Some(rel);
                self.prefs.last_checked = Some(now);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.save();
    }
    pub fn tick(&mut self, ctx: &Context) {
        if !LIVE {
            return;
        }
        let now = Utc::now().timestamp();
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return;
                }
                Err(_) => Err(UNAVAILABLE),
            };
            self.pending = None;
            self.finish(result, now);
        }
        if !self.prefs.automatic {
            return;
        }
        if let Some(delay) = self.after.checked_duration_since(Instant::now()) {
            ctx.request_repaint_after(delay);
            return;
        }
        if self.prefs.due(now) {
            self.start(ctx);
            return;
        }
        let mut next = self.prefs.last_attempt.unwrap().saturating_add(DAY);
        if self.available() && self.error.is_none() {
            let remind = self.prefs.remind_after.unwrap_or_default();
            if now >= remind {
                self.show = true;
                self.prefs.remind_after = Some(now + DAY);
                self.save();
            } else {
                next = next.min(remind)
            }
        }
        ctx.request_repaint_after(Duration::from_secs((next - now).clamp(1, 3600) as u64));
    }
    pub fn panel(&mut self, ui: &mut Ui, c: &Canvas, x: f32, edge: f32) {
        let p = &c.p;
        let t = tone();
        let width = edge - x;
        text(p, x, 376., "Updates", 17., t.ink);
        if self.unsaved {
            atlas::end(p, edge, 376., "Could not save update settings.", 13., t.hot);
        } else if let Some(date) = self
            .prefs
            .last_checked
            .and_then(|s| DateTime::from_timestamp(s, 0))
        {
            let dt = date.with_timezone(&Local);
            atlas::end(
                p,
                edge,
                376.,
                locale::msg(
                    "Last checked {0}",
                    &[&format!(
                        "{}  {}",
                        locale::date(dt.date_naive()),
                        dt.format("%H:%M")
                    )],
                ),
                13.,
                t.mute,
            );
        }
        let busy = self.pending.is_some();
        let (status, col) = if busy {
            ("Checking for updates…".to_owned(), t.tab)
        } else if let Some(e) = self.error {
            (e.to_owned(), t.hot)
        } else if let Some(rel) = self.newer() {
            (locale::msg("Version {0} is available", &[&rel.tag]), t.tab)
        } else if self.prefs.last_checked.is_some() {
            ("You’re up to date.".to_owned(), palette::success())
        } else {
            ("Ready to check GitHub Releases.".to_owned(), t.mute)
        };
        let pt = pos2(x + 6., 417.);
        if busy && !interface::options().reduced {
            let angle = ui.input(|i| i.time) as f32 * 5.;
            p.add(Shape::line(
                (0..20)
                    .map(|i| pt + Vec2::angled(angle + i as f32 * 0.24) * 5.)
                    .collect(),
                (2., col),
            ));
            ui.ctx().request_repaint();
        } else {
            p.circle_filled(pt, 4., col);
        }
        text(p, x + 21., 417., status, 14., t.ink);
        if busy {
            p.rect_filled(r(x, 443., width, 40.), 7, t.grid.gamma_multiply(0.3));
            center(
                p,
                pos2(x + width / 2., 463.),
                "Checking for updates…",
                13.,
                t.mute,
            );
        } else if let Some(rel) = self.newer() {
            let half = (width - 58.) * 0.5;
            let setup = rel.installer();
            let has_setup = setup.is_some();
            if c.button(
                ui,
                r(x, 443., if has_setup { half } else { width - 49. }, 40.),
                Some(if setup.is_some() { 19 } else { 24 }),
                if setup.is_some() {
                    "Download update"
                } else {
                    "View release"
                },
                Kind::Gold,
            ) {
                ui.ctx()
                    .open_url(OpenUrl::new_tab(setup.unwrap_or_else(|| rel.page())));
            }
            if has_setup
                && c.button(
                    ui,
                    r(x + half + 9., 443., half, 40.),
                    Some(24),
                    "What’s new?",
                    Kind::Normal,
                )
            {
                ui.ctx().open_url(OpenUrl::new_tab(rel.page()));
            }
            if c.icon_button(
                ui,
                r(edge - 40., 443., 40., 40.),
                12,
                "Check for updates",
                Kind::Normal,
            ) {
                self.start(ui.ctx());
            }
        } else if c.button(
            ui,
            r(x, 443., width, 40.),
            Some(12),
            if self.error.is_some() {
                "Try again"
            } else {
                "Check for updates"
            },
            Kind::Normal,
        ) {
            self.start(ui.ctx());
        }
        let old = self.prefs.automatic;
        atlas::appearance::toggle_row(
            ui,
            p,
            x,
            edge,
            516.,
            "Automatically check for updates",
            &mut self.prefs.automatic,
        );
        if self.prefs.automatic != old {
            self.save();
            self.show = false;
            ui.ctx().request_repaint();
        }
    }
}

impl State {
    pub fn update_toast(&mut self, ctx: &Context, art: &Art) {
        if self.page == Page::Settings && self.atlas.tab == atlas::SettingsTab::About {
            self.updates.show = false;
        }
        if self.menu.is_some() || self.message.is_some() {
            return;
        }
        let id = Id::new("release-toast");
        let tag = self
            .updates
            .newer()
            .filter(|_| self.updates.show)
            .map(|r| r.tag.clone());
        let Some((tag, alpha)) = motion::popup(ctx, id, tag, 0.2, 0.16) else {
            return;
        };
        let size = vec2(350., 132.);
        Area::new(id.with("area"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-24., -48.))
            .default_size(size)
            .movable(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(alpha);
                if !self.updates.show {
                    ui.disable();
                }
                let (b, _) = ui.allocate_exact_size(size, Sense::hover());
                let c = Canvas {
                    p: ui.painter().clone(),
                    art,
                    uv: None,
                    street_blur: None,
                };
                c.dropdown_glass(b);
                let p = &c.p;
                let t = tone();
                let x = b.left() + 16.;
                let y = b.top();
                brand::badge(p, r(x, y + 16., 42., 42.));
                text(p, x + 54., y + 26., "Update available", 16., t.ink);
                text(
                    p,
                    x + 54.,
                    y + 49.,
                    locale::msg("Version {0} is available", &[&tag]),
                    13.,
                    t.mute,
                );
                if c.icon_button(
                    ui,
                    r(b.right() - 43., y + 6., 36., 36.),
                    8,
                    "Dismiss notification",
                    Kind::Plain,
                ) {
                    self.updates.show = false;
                }
                if c.button(ui, r(x, y + 76., 126., 38.), None, "Later", Kind::Normal) {
                    self.updates.show = false;
                    self.updates.prefs.remind_after = Some(Utc::now().timestamp() + DAY);
                    self.updates.save();
                }
                if c.button(
                    ui,
                    r(x + 136., y + 76., 182., 38.),
                    None,
                    "View update",
                    Kind::Gold,
                ) {
                    self.updates.show = false;
                    if self.page != Page::Settings {
                        self.atlas.previous = Some(self.page);
                    }
                    self.page = Page::Settings;
                    self.atlas.tab = atlas::SettingsTab::About;
                    self.entered = ctx.input(|i| i.time);
                }
            });
    }
}

#[cfg(any(test, feature = "proof"))]
impl Updates {
    pub fn sample(&mut self, setup: bool) {
        self.finish(
            Ok(Release {
                tag: "v9.10.0".into(),
                setup,
            }),
            Utc::now().timestamp(),
        );
        self.show = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_only() {
        let mut raw =
            serde_json::json!({"tag_name":"v9.10.0","draft":false,"prerelease":false,"assets":[]});
        let check = |v: &serde_json::Value| parse(v.to_string().as_bytes());
        assert!(check(&raw).unwrap().newer());
        for key in ["draft", "prerelease"] {
            raw[key] = true.into();
            assert!(check(&raw).is_err());
            raw[key] = false.into();
        }
        for bad in ["v1.0.0-rc.1", "broken", "v1.0.0/../../file"] {
            raw["tag_name"] = bad.into();
            assert!(check(&raw).is_err());
        }
        raw["tag_name"] = format!("{}+build", env!("CARGO_PKG_VERSION")).into();
        assert!(!check(&raw).unwrap().newer());
    }
    #[test]
    fn installer_must_match() {
        let name = "UCE-Atlas-9.10.0-Windows-x64-Setup.exe";
        let mut raw = serde_json::json!({"tag_name":"v9.10.0","draft":false,"prerelease":false,"assets":[{"name":name,"browser_download_url":"https://example.com"}]});
        assert!(!parse(raw.to_string().as_bytes()).unwrap().setup);
        raw["assets"][0]["browser_download_url"] =
            format!("{REPO}/releases/download/v9.10.0/{name}").into();
        assert!(parse(raw.to_string().as_bytes()).unwrap().setup);
    }
    #[test]
    fn failed_check_survives_restart_and_recovers() {
        let mut updates = Updates::load();
        let current = || Release {
            tag: format!("v{}", env!("CARGO_PKG_VERSION")),
            setup: true,
        };
        updates.finish(Ok(current()), 100);
        updates.finish(Err(UNAVAILABLE), 200);
        let stored = serde_json::to_vec(&updates.prefs).unwrap();
        let mut restarted = Updates::from_prefs(serde_json::from_slice(&stored).unwrap());
        assert!(restarted.error.is_some());
        assert_eq!(restarted.prefs.last_checked, Some(100));
        assert!(!restarted.available());
        restarted.finish(Ok(current()), 300);
        assert!(Updates::from_prefs(restarted.prefs).error.is_none());
    }
    #[test]
    fn daily_schedule_and_new_version_reset_reminder() {
        let mut u = Updates::load();
        u.sample(true);
        let t = u.prefs.last_checked.unwrap();
        assert!(!u.prefs.due(t + DAY - 1));
        assert!(u.prefs.due(t + DAY));
        u.prefs.remind_after = Some(t + DAY);
        u.finish(
            Ok(Release {
                tag: "v9.10.0".into(),
                setup: true,
            }),
            t + 10,
        );
        assert_eq!(u.prefs.remind_after, Some(t + DAY));
        u.finish(
            Ok(Release {
                tag: "v9.10.1".into(),
                setup: true,
            }),
            t + 20,
        );
        assert_eq!(u.prefs.remind_after, None);
        u.prefs.automatic = false;
        assert!(!u.prefs.due(t + DAY * 2));
    }
    #[test]
    fn schedule_preserves_previous_success() {
        let mut u = Updates::load();
        assert!(u.prefs.due(1));
        u.finish(
            Ok(Release {
                tag: "9.10.0".into(),
                setup: false,
            }),
            10,
        );
        u.prefs.remind_after = Some(DAY + 10);
        u.finish(Err(UNAVAILABLE), 20);
        let mut prefs: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&u.prefs).unwrap()).unwrap();
        assert!(u.available());
        assert_eq!(prefs.last_checked, Some(10));
        assert_eq!(prefs.remind_after, Some(DAY + 10));
        assert!(!prefs.due(DAY + 19));
        assert!(prefs.due(DAY + 20));
        prefs.automatic = false;
        assert!(!prefs.due(2 * DAY));
    }
    #[test]
    #[ignore = "requires access to GitHub"]
    fn github_live() {
        println!("{:?}", fetch().unwrap());
    }
}
