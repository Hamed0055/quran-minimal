// Profile operations run under the existing single-reader lock.
use crate::model::{atomic, valid, State};
use anyhow::{ensure, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn snapshots(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_prefix("daily-"))
            .and_then(|v| v.strip_suffix(".json"))
            .is_some_and(|v| v.len() == 10 && v.bytes().all(|b| b.is_ascii_digit()))
        {
            files.push(path);
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    Ok(files)
}

fn decode(bytes: &[u8]) -> Result<State> {
    let s: State = serde_json::from_slice(bytes)?;
    ensure!(valid(s.place), "Invalid reading position");
    ensure!(
        s.progress
            .months
            .values()
            .flatten()
            .all(|d| (1..=30).contains(d)),
        "Invalid daily progress"
    );
    Ok(s)
}

#[cfg(not(feature = "sqlite"))]
pub fn load(root: &Path) -> Result<State> {
    if !root.try_exists()? {
        return Ok(State::default());
    }
    let path = root.join("state.json");
    let present = path.try_exists()?;
    if present {
        let bytes = fs::read(&path)?;
        if let Ok(state) = decode(&bytes) {
            return Ok(state);
        }
    }
    let previous = root.join("previous.json");
    let mut candidates = snapshots(root)?;
    if previous.try_exists()? {
        candidates.insert(0, previous);
    }
    if !present && candidates.is_empty() {
        return Ok(State::default());
    }
    for file in candidates {
        if let Ok(mut state) = fs::read(&file)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| decode(&bytes))
        {
            if present {
                let quarantine = tempfile::Builder::new()
                    .prefix("damaged-")
                    .suffix(".json")
                    .tempfile_in(root)?;
                fs::copy(&path, quarantine.path())?;
                quarantine.keep()?;
            }
            atomic(&path, &serde_json::to_vec(&state)?)?;
            state.recovered = true;
            eprintln!("Restored local reading profile from {}", file.display());
            return Ok(state);
        }
    }
    anyhow::bail!(
        "No readable profile backup in {}. Existing files were preserved.",
        root.display()
    )
}

#[cfg(not(feature = "sqlite"))]
pub fn save(root: &Path, _state: &State, day: i64, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(root)?;
    let path = root.join("state.json");
    let old = if path.try_exists()? {
        Some(fs::read(&path)?)
    } else {
        None
    };
    snapshot(root, day, old.as_deref().unwrap_or(bytes))?;
    if let Some(old) = old {
        if old == bytes {
            return Ok(());
        }
        decode(&old)?;
        // The primary is replaced atomically, leaving its previous inode intact.
        let previous = root.join("previous.json");
        let link = root.join(".previous-link");
        if link.try_exists()? {
            fs::remove_file(&link)?;
        }
        if fs::hard_link(&path, &link).is_ok() {
            fs::rename(&link, &previous)?;
        } else {
            atomic(&previous, &old)?;
        }
    }
    atomic(&path, bytes)
}

#[cfg(all(test, not(feature = "sqlite")))]
mod tests {
    use super::*;
    #[test]
    fn rotation_and_recovery() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut s = State::default();
        for day in 1..=10 {
            s.place = (2, day);
            s.save_in(root, day as i64)?;
        }
        assert_eq!(snapshots(root)?.len(), 7);
        fs::write(root.join("state.json"), b"{")?;
        let recovered = load(root)?;
        assert!(recovered.recovered);
        assert_eq!(recovered.place, (2, 9));
        assert_eq!(load(root)?.place, (2, 9));
        fs::remove_file(root.join("state.json"))?;
        fs::write(root.join("previous.json"), b"{}")?;
        assert_eq!(load(root)?.place, (2, 9));
        Ok(())
    }
    #[test]
    fn damaged_profile_is_never_reset() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("state.json");
        fs::write(&path, b"broken")?;
        assert!(load(dir.path()).is_err());
        assert_eq!(fs::read(path)?, b"broken");
        Ok(())
    }
}

fn snapshot(root: &Path, day: i64, source: &[u8]) -> Result<()> {
    let snapshot = root.join(format!("daily-{day:010}.json"));
    if !snapshot.try_exists()? {
        decode(source)?;
        atomic(&snapshot, source)?;
        for expired in snapshots(root)?.into_iter().skip(7) {
            fs::remove_file(expired)?;
        }
    }
    Ok(())
}

#[cfg(feature = "sqlite")]
mod sqlite;
#[cfg(feature = "sqlite")]
pub use sqlite::{load, save};

#[cfg(test)]
#[test]
fn unchanged_state_still_snapshots_on_a_new_day() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut s = State {
        place: (2, 255),
        ..Default::default()
    };
    let blocked = dir.path().join("blocked");
    fs::write(&blocked, b"occupied")?;
    assert!(s.save_in(&blocked, 1).is_err());
    s.save_in(dir.path(), 1)?;
    s.save_in(dir.path(), 1)?;
    s.save_in(dir.path(), 2)?;
    assert_eq!(snapshots(dir.path())?.len(), 2);
    assert_eq!(load(dir.path())?.place, (2, 255));
    Ok(())
}
