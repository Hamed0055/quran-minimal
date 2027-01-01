// Each revision owns its plan records. Deleting an expired revision cascades.
use super::*;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

fn connect(path: &Path) -> Result<Connection> {
    #[cfg(unix)]
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    let db = Connection::open(path)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > 1 {
        anyhow::bail!(std::io::Error::other("Newer database schema"));
    }
    db.execute_batch(include_str!("schema.sql"))?;
    Ok(db)
}

fn restore(db: &Connection, id: i64, bytes: &[u8]) -> Result<State> {
    let mut state = decode(bytes)?;
    let mut stmt = db.prepare_cached("SELECT verse FROM bookmarks WHERE revision=?")?;
    for row in stmt.query_map([id], |r| r.get::<_, String>(0))? {
        state.progress.bookmarks.insert(row?);
    }
    for (sql, entries) in [
        (
            "SELECT month,day FROM completions WHERE revision=?",
            &mut state.progress.months,
        ),
        (
            "SELECT month,day FROM activity WHERE revision=?",
            &mut state.activity,
        ),
    ] {
        let mut stmt = db.prepare_cached(sql)?;
        for row in stmt.query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)? as usize))
        })? {
            let (month, day) = row?;
            entries.entry(month).or_default().insert(day);
        }
    }
    let mut stmt =
        db.prepare_cached("SELECT day,month,surah,verse FROM positions WHERE revision=?")?;
    let mut rows = stmt.query([id])?;
    while let Some(row) = rows.next()? {
        state.positions.insert(
            row.get::<_, u32>(0)? as usize,
            (
                row.get(1)?,
                (
                    row.get::<_, u32>(2)? as usize,
                    row.get::<_, u32>(3)? as usize,
                ),
            ),
        );
    }
    Ok(state)
}

fn store(db: &Connection, state: &State, bytes: &[u8]) -> Result<()> {
    let mut core = decode(bytes)?;
    core.progress.bookmarks.clear();
    core.progress.months.clear();
    core.positions.clear();
    core.activity.clear();
    db.execute(
        "INSERT INTO profiles(document) VALUES (?)",
        [serde_json::to_vec(&core)?],
    )?;
    let id = db.last_insert_rowid();
    let mut stmt = db.prepare_cached("INSERT INTO bookmarks VALUES (?,?)")?;
    for verse in &state.progress.bookmarks {
        stmt.execute((id, verse))?;
    }
    for (sql, entries) in [
        (
            "INSERT INTO completions VALUES (?,?,?)",
            &state.progress.months,
        ),
        ("INSERT INTO activity VALUES (?,?,?)", &state.activity),
    ] {
        let mut stmt = db.prepare_cached(sql)?;
        for (month, days) in entries {
            for day in days {
                stmt.execute((id, month, *day as i64))?;
            }
        }
    }
    let mut stmt = db.prepare_cached("INSERT INTO positions VALUES (?,?,?,?,?)")?;
    for (day, (month, (s, a))) in &state.positions {
        stmt.execute((id, *day as i64, month, *s as i64, *a as i64))?;
    }
    Ok(())
}

fn read(path: &Path) -> Result<Option<State>> {
    let db = connect(path)?;
    let mut query =
        db.prepare("SELECT revision,document FROM profiles ORDER BY revision DESC LIMIT 2")?;
    let mut rows = query.query([])?;
    let mut damaged = false;
    while let Some(row) = rows.next()? {
        let bytes: Vec<u8> = row.get(1)?;
        if let Ok(mut state) = restore(&db, row.get(0)?, &bytes) {
            state.recovered = damaged;
            return Ok(Some(state));
        }
        damaged = true;
    }
    ensure!(!damaged, "Both profile revisions are unreadable");
    Ok(None)
}

pub fn load(root: &Path) -> Result<State> {
    let path = root.join("reader.sqlite3");
    let mut damaged = false;
    if path.try_exists()? {
        match read(&path) {
            Ok(Some(s)) => return Ok(s),
            Ok(None) => (),
            Err(err) => {
                if let Some(sql) = err.downcast_ref::<rusqlite::Error>() {
                    if !matches!(
                        sql.sqlite_error_code(),
                        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
                    ) {
                        return Err(err);
                    }
                } else if err.downcast_ref::<std::io::Error>().is_some() {
                    return Err(err);
                }
                damaged = true;
            }
        }
    }
    let files = snapshots(root)?;
    if damaged || !files.is_empty() {
        for source in files {
            if let Ok(mut s) = fs::read(source)
                .map_err(anyhow::Error::from)
                .and_then(|v| decode(&v))
            {
                if damaged {
                    let quarantine = tempfile::Builder::new()
                        .prefix("damaged-")
                        .tempdir_in(root)?
                        .keep();
                    for name in ["reader.sqlite3", "reader.sqlite3-wal", "reader.sqlite3-shm"] {
                        if root.join(name).try_exists()? {
                            fs::rename(root.join(name), quarantine.join(name))?;
                        }
                    }
                }
                s.recovered = true;
                return Ok(s);
            }
        }
        anyhow::bail!("No usable daily snapshot. The SQLite profile was preserved.");
    }
    let original = root
        .with_file_name("org.offline.QuranReader.Minimal")
        .join("state.json");
    if original.try_exists()? {
        decode(&fs::read(original)?)
    } else {
        Ok(State::default())
    }
}

pub fn save(root: &Path, state: &State, day: i64, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(root)?;
    let db = if let Some(db) = state.database.get() {
        db
    } else {
        let db = connect(&root.join("reader.sqlite3"))?;
        state.database.get_or_init(|| db)
    };
    // After the first successful commit we already have the prior revision.
    let damaged = if let Some((_, old)) = &state.last_saved {
        snapshot(root, day, old)?;
        false
    } else {
        let record: Option<(i64, Vec<u8>)> = db
            .query_row(
                "SELECT revision,document FROM profiles ORDER BY revision DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let old = match &record {
            Some((id, doc)) if decode(doc).is_ok() => {
                Some(serde_json::to_vec(&restore(db, *id, doc)?)?)
            }
            _ => None,
        };
        snapshot(root, day, old.as_deref().unwrap_or(bytes))?;
        if old.as_deref() == Some(bytes) {
            return Ok(());
        }
        record.is_some() && old.is_none()
    };
    let tx = db.unchecked_transaction()?;
    if damaged {
        tx.execute(
            "DELETE FROM profiles WHERE revision=(SELECT max(revision) FROM profiles)",
            [],
        )?;
    }
    store(&tx, state, bytes)?;
    tx.execute(
        "DELETE FROM profiles WHERE revision < (SELECT max(revision)-1 FROM profiles)",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_corruption_recovery() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let legacy = temp.path().join("org.offline.QuranReader.Minimal");
        fs::create_dir(&legacy)?;
        let old = legacy.join("state.json");
        let bytes = br#"{"place":[2,255],"wpm":120}"#;
        fs::write(&old, bytes)?;
        let root = temp.path().join("trial");
        fs::create_dir(&root)?;
        let mut s = load(&root)?;
        assert_eq!(s.place, (2, 255));
        s.progress.bookmarks.insert("2:255".into());
        s.progress
            .months
            .entry("1448-01".into())
            .or_default()
            .insert(3);
        s.activity.entry("1448-01".into()).or_default().insert(7);
        s.positions.insert(1, ("1448-01".into(), (2, 3)));
        for i in 1..=10 {
            s.place = (2, i);
            s.save_in(&root, i as i64)?;
        }
        assert_eq!(snapshots(&root)?.len(), 7);
        assert_eq!(load(&root)?.place, (2, 10));
        assert_eq!(serde_json::to_vec(&load(&root)?)?, serde_json::to_vec(&s)?);
        let db = s.database.get().unwrap();
        assert_eq!(
            db.query_row("SELECT completed FROM monthly_totals", [], |row| row
                .get::<_, i32>(0))?,
            1
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM positions", [], |row| row
                .get::<_, i32>(0))?,
            2
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM profiles", [], |row| row
                .get::<_, i32>(0))?,
            2
        );
        db.execute("UPDATE profiles SET document=x'00' WHERE revision=(SELECT max(revision) FROM profiles)",[])?;
        drop(s);
        let mut restored = load(&root)?;
        assert_eq!(restored.place, (2, 9));
        assert!(restored.recovered);
        restored.save_in(&root, 10)?;
        drop(restored);
        fs::write(root.join("reader.sqlite3"), b"corrupt sqlite")?;
        let fallback = load(&root)?;
        assert!(fallback.recovered);
        assert_eq!(fallback.place, (2, 9));
        assert_eq!(fallback.wpm, 120);
        assert_eq!(fs::read(old)?, bytes);
        Ok(())
    }
}
