//! NASA POWER daily responses. Version the key when parameters or units change.
use super::{CityData, Location, Problem, Query, city_data};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    sync::Mutex,
    time::Duration,
};

const LIMIT: u64 = 128 * 1024 * 1024;
const MAX_FILE: u64 = 16 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(24 * 3600);
static GENERATION: Mutex<u64> = Mutex::new(0);

fn key(loc: Location, q: Query) -> String {
    let (_, lat, lon) = loc.info();
    format!(
        "v1-{:016x}{:016x}-{}-{}.json",
        lat.to_bits(),
        lon.to_bits(),
        q.start.format("%Y%m%d"),
        q.end.format("%Y%m%d")
    )
}

fn owned(name: &str) -> bool {
    let Some(s) = name
        .strip_prefix("v1-")
        .and_then(|s| s.strip_suffix(".json"))
    else {
        return false;
    };
    let mut parts = s.split('-');
    parts
        .next()
        .is_some_and(|p| p.len() == 32 && p.bytes().all(|c| c.is_ascii_hexdigit()))
        && (0..2).all(|_| {
            parts
                .next()
                .is_some_and(|p| p.len() == 8 && p.bytes().all(|c| c.is_ascii_digit()))
        })
        && parts.next().is_none()
}

fn regular(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !m.is_symlink()
}
fn check(dir: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(dir)?;
    if !m.is_dir() || !regular(&m) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn maintain(dir: &Path, limit: u64) -> io::Result<u64> {
    if let Err(e) = check(dir) {
        return if e.kind() == io::ErrorKind::NotFound {
            Ok(0)
        } else {
            Err(e)
        };
    }
    let mut files = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(dir)? {
        let f = entry?;
        if !f.file_name().to_str().is_some_and(owned) {
            continue;
        }
        let m = f.metadata()?;
        if !m.is_file() || !regular(&m) {
            continue;
        }
        total += m.len();
        files.push((m.modified()?, f.path(), m.len()));
    }
    if total > limit || limit == 0 {
        files.sort_unstable();
        for (_, path, size) in files {
            if limit > 0 && total <= limit {
                break;
            }
            fs::remove_file(path)?;
            total -= size;
        }
    }
    Ok(total)
}
pub(crate) fn usage(root: &Path, clear: bool) -> io::Result<u64> {
    let mut generation = GENERATION.lock().unwrap_or_else(|e| e.into_inner());
    if clear {
        *generation += 1;
    }
    maintain(&root.join("climate"), if clear { 0 } else { u64::MAX })
}

fn read(dir: &Path, name: &str, loc: Location, q: Query) -> Option<(CityData, bool)> {
    check(dir).ok()?;
    let path = dir.join(name);
    let m = fs::symlink_metadata(&path).ok()?;
    if !m.is_file() || !regular(&m) || m.len() > MAX_FILE {
        return None;
    }
    let mut raw = String::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FILE + 1)
        .read_to_string(&mut raw)
        .ok()?;
    if raw.len() as u64 > MAX_FILE {
        return None;
    }
    let data = city_data(loc, q, &raw).ok()?;
    data.stats.as_ref()?;
    let fresh = m
        .modified()
        .ok()
        .and_then(|v| v.elapsed().ok())
        .is_some_and(|age| age < FRESH);
    Some((data, fresh))
}

fn save(dir: &Path, name: &str, body: &str, started: u64) -> io::Result<()> {
    let generation = GENERATION.lock().unwrap_or_else(|e| e.into_inner());
    if started != *generation || body.len() as u64 > MAX_FILE {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    check(dir)?;
    crate::storage::atomic(&dir.join(name), body.as_bytes())?;
    maintain(dir, LIMIT)?;
    Ok(())
}

pub(super) fn generation() -> u64 {
    *GENERATION.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn load(
    root: &Path,
    started: u64,
    loc: Location,
    q: Query,
    fetch: impl FnOnce() -> Result<String, Problem>,
) -> Result<CityData, Problem> {
    let dir = root.join("climate");
    let name = key(loc, q);
    let cached = match read(&dir, &name, loc, q) {
        Some((data, true)) => return Ok(data),
        other => other.map(|(data, _)| data),
    };
    let result = fetch().and_then(|body| {
        let data = city_data(loc, q, &body).map_err(|_| Problem::InvalidResponse)?;
        if data.stats.is_some() {
            // Disk failures must not discard a successful network response.
            let _ = save(&dir, &name, &body, started);
        }
        Ok(data)
    });
    match (result, cached) {
        (
            Err(
                Problem::Timeout
                | Problem::Connection
                | Problem::InvalidResponse
                | Problem::Http(408 | 429 | 500..=599),
            ),
            Some(mut old),
        ) => {
            old.stale = true;
            Ok(old)
        }
        (result, _) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = r#"{"properties":{"parameter":{"T2M":{"20240501":10.0}}}}"#;
    #[test]
    fn offline_recovery_expiry_isolation_and_clear() {
        let root = std::env::temp_dir().join(format!(
            "atlas-offline-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let loc = Location::City(2);
        let q = Query {
            primary: loc,
            comparison: None,
            start: "2024-05-01".parse().unwrap(),
            end: "2024-05-01".parse().unwrap(),
        };
        let epoch = generation();
        let dir = root.join("climate");
        let path = dir.join(key(loc, q));
        let get = |f: fn() -> Result<String, Problem>| load(&root, epoch, loc, q, f);
        assert!(get(|| Ok("{}".into())).is_err());
        assert!(!path.exists());
        assert!(!get(|| Ok(GOOD.into())).unwrap().stale);
        assert_eq!(usage(&root, false).unwrap(), GOOD.len() as u64);
        assert_eq!(
            get(|| panic!("fresh cache must skip network"))
                .unwrap()
                .daily[0]
                .1,
            Some(10.)
        );
        assert!(load(&root, epoch, Location::City(3), q, || Err(Problem::Timeout)).is_err());
        assert!(
            load(
                &root,
                epoch,
                loc,
                Query {
                    end: q.end.succ_opt().unwrap(),
                    ..q
                },
                || Err(Problem::Connection)
            )
            .is_err()
        );
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - FRESH - Duration::from_secs(2))
            .unwrap();
        for problem in [
            Problem::Timeout,
            Problem::Connection,
            Problem::Http(503),
            Problem::Http(429),
        ] {
            assert!(load(&root, epoch, loc, q, || Err(problem)).unwrap().stale);
        }
        assert!(get(|| Ok("<html>".into())).unwrap().stale);
        assert!(get(|| Err(Problem::Http(400))).is_err());
        fs::write(&path, "corrupt").unwrap();
        assert!(get(|| Err(Problem::Connection)).is_err());
        assert!(get(|| Ok(GOOD.into())).is_ok());
        fs::write(dir.join("notes.json"), "keep").unwrap();
        assert_eq!(usage(&root, true).unwrap(), 0);
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(dir.join("notes.json")).unwrap(), "keep");
        assert!(get(|| Ok(GOOD.into())).is_ok());
        assert!(!path.exists(), "late write after clearing");
        fs::remove_dir_all(root).unwrap();
    }
}
