use super::*;
use chrono::Utc;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry {
    Load(bool),
    Export,
    Save(bool),
}

pub struct Failure {
    pub title: &'static str,
    pub detail: String,
    pub retry: Option<Retry>,
    pub accepted: bool,
}

impl Failure {
    fn notice(title: &'static str, detail: String, retry: Option<Retry>) -> Notice {
        Notice::Error(Self {
            title,
            detail,
            retry,
            accepted: false,
        })
    }
    pub fn load(data::LoadError(place, problem): data::LoadError, trend: bool) -> Notice {
        use data::Problem::*;
        log("observations", problem);
        let (hint, retry) = match problem {
            Connection => (
                "Cannot connect to NASA POWER. Check your internet connection and try again.",
                true,
            ),
            Timeout | Http(408 | 504) => (
                "NASA POWER took too long to respond. Try again or select a shorter period.",
                true,
            ),
            Http(429) => (
                "NASA POWER request limit reached. Wait a few minutes before trying again.",
                true,
            ),
            Http(400 | 413 | 422) => (
                "NASA POWER rejected the request. Check the location and dates or select a shorter period.",
                false,
            ),
            Http(_) => ("NASA POWER is unavailable. Try again later.", true),
            InvalidResponse => ("NASA POWER sent unreadable data. Try again later.", true),
            Interrupted => ("Loading interrupted", true),
            InvalidDates => ("Start date must be on or before end date.", false),
            InvalidLocation => ("Select a location within Ukraine", false),
            Empty => (
                "No temperature readings for this location. Select a different period or location.",
                false,
            ),
        };
        let title = if problem == Empty {
            "No data"
        } else {
            "Could not load observations"
        };
        let detail = match place {
            Some(p) => format!("{} — {}", p.display(), tr(hint)),
            None => tr(hint).into(),
        };
        Self::notice(title, detail, retry.then_some(Retry::Load(trend)))
    }
    pub fn dialog() -> Notice {
        log("CSV dialog", io::ErrorKind::Other);
        Self::notice(
            "Could not save the CSV file.",
            tr("Could not open the file dialog.").into(),
            Some(Retry::Export),
        )
    }
    pub fn write(title: &'static str, error: &io::Error, retry: Option<Retry>) -> Notice {
        log(title, error.kind());
        let hint = match error.kind() {
            io::ErrorKind::StorageFull => "Free up disk space and try again.",
            _ if retry == Some(Retry::Export) => {
                "Close the file if it is open or choose another folder."
            }
            _ => {
                "Check that you can write to the UCE Atlas folder and that the disk has free space."
            }
        };
        Self::notice(title, tr(hint).into(), retry)
    }
}

// Only fixed operation labels and error categories. Never include a request URL,
// coordinates, a server response, a user-selected path or system error text.
pub fn log(operation: &'static str, category: impl std::fmt::Debug) {
    if !cfg!(any(test, feature = "proof")) {
        let now = Utc::now();
        let _ = append(
            &library::dir().join("logs"),
            now.date_naive(),
            &format!("{} {operation} {category:?}", now.to_rfc3339()),
        );
    }
}

fn cleanup(dir: &Path, today: NaiveDate) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for item in entries.flatten() {
        let name = item.file_name();
        if let Some(date) = name
            .to_str()
            .and_then(|n| n.strip_prefix("errors-"))
            .and_then(|n| n.strip_suffix(".log"))
            .filter(|s| s.len() == 10)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            && (today - date).num_days() >= 7
            && item.file_type().is_ok_and(|t| t.is_file())
        {
            let _ = fs::remove_file(item.path());
        }
    }
}

pub fn startup() {
    if !cfg!(any(test, feature = "proof")) {
        cleanup(&library::dir().join("logs"), Utc::now().date_naive());
    }
}

fn append(dir: &Path, today: NaiveDate, line: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("errors-{today}.log"));
    if !path.try_exists()? {
        cleanup(dir, today);
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    if file.metadata()?.len() + (line.len() as u64) < 256 * 1024 {
        writeln!(file, "{line}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::{LoadError, Problem::*};

    #[test]
    fn localized_retry_only_for_transient_errors() {
        let old = locale::prefs();
        locale::set(locale::Preferences { language: 2, ..old });
        for (problem, retry) in [
            (Connection, true),
            (Timeout, true),
            (Http(503), true),
            (Http(429), true),
            (InvalidResponse, true),
            (Http(422), false),
            (Empty, false),
        ] {
            let Notice::Error(f) = Failure::load(LoadError(Some(Location::City(0)), problem), true)
            else {
                panic!()
            };
            assert_eq!(f.retry, retry.then_some(Retry::Load(true)));
            assert!(f.detail.starts_with("Київ — "));
            assert!(
                f.detail
                    .split_once(" — ")
                    .unwrap()
                    .1
                    .chars()
                    .any(|c| ('а'..='я').contains(&c))
            );
        }
        locale::set(old);
    }

    #[test]
    fn logs_are_bounded_and_cleanup_only_removes_old_logs() {
        let dir = std::env::temp_dir().join(format!(
            "uce-errors-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let date = |day| NaiveDate::from_ymd_opt(2026, 1, day).unwrap();
        append(&dir, date(1), "old").unwrap();
        append(&dir, date(2), "keep").unwrap();
        fs::write(dir.join("other.log"), "keep").unwrap();
        append(&dir, date(8), "now").unwrap();
        append(&dir, date(8), &"x".repeat(256 * 1024)).unwrap();
        assert!(!dir.join("errors-2026-01-01.log").exists());
        assert!(dir.join("errors-2026-01-02.log").exists());
        assert!(dir.join("other.log").exists());
        assert_eq!(
            fs::read_to_string(dir.join("errors-2026-01-08.log")).unwrap(),
            "now\n"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pending_error_waits_for_modal_and_ignores_changed_selection() {
        let mut state = State::new();
        let query = data::example().query;
        state.query = query.into();
        let (tx, rx) = mpsc::channel();
        state.pending = Some(Pending {
            query,
            trend: false,
            rx,
        });
        tx.send(Err(LoadError(None, Timeout))).unwrap();
        state.message = Some(Notice::Info("Location saved"));
        state.poll();
        assert!(matches!(state.message.take(), Some(Notice::Info(_))));
        state.query.primary = None;
        state.poll();
        assert!(state.pending.is_none() && state.message.is_none());
    }

    #[test]
    fn superseded_request_releases_controls_before_network_finishes() {
        let mut state = State::new();
        let report = data::example();
        let query = report.query;
        state.query = query.into();
        state.report = Some(report);
        let (tx, rx) = mpsc::channel();
        state.pending = Some(Pending {
            rx,
            query,
            trend: false,
        });
        state.query.comparison = None;
        state.poll();
        assert!(state.pending.is_none());
        assert!(tx.send(Err(LoadError(None, Timeout))).is_err());
        assert!(state.message.is_none());
        state.query = query.into();
        assert!(state.current().is_some());
    }
    #[test]
    fn retry_click_reloads_bundled_report_after_fade() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = Explorer {
            state: State::atlas_boot(&ctx),
            art: Art::new(&ctx),
        };
        let query = data::example().query;
        app.state.query = query.into();
        let (tx, rx) = mpsc::channel();
        app.state.pending = Some(Pending {
            query,
            trend: false,
            rx,
        });
        drop(tx);
        let frame = |app: &mut Explorer, time, events| {
            let input = RawInput {
                screen_rect: Some(r(0., 0., 1440., 900. + window::HEIGHT)),
                time: Some(time),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| app.frame(ctx))
        };
        let _ = frame(&mut app, 0., vec![]);
        let _ = frame(&mut app, 0.5, vec![]);
        let out = frame(&mut app, 1., vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Try again" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        let _ = frame(&mut app, 1.02, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let _ = frame(
                &mut app,
                if pressed { 1.04 } else { 1.06 },
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        let _ = frame(&mut app, 1.08, vec![]);
        assert!(
            matches!(&app.state.message,Some(Notice::Error(f)) if f.accepted),
            "retry not accepted at {pos:?}"
        );
        assert!(app.state.pending.is_none());
        let _ = frame(&mut app, 1.4, vec![]);
        assert!(app.state.message.is_none());
        assert_eq!(app.state.query.request(), Some(query));
        let task = app.state.pending.take().unwrap();
        assert!(!task.trend);
        let report = task
            .rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert_eq!(report.query, query);
    }
}
