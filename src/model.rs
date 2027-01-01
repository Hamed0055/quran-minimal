pub use crate::fold::{digits, fold};
use crate::reference::*;
use anyhow::{ensure, Result};
use icu_calendar::{cal::Hijri, Date};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const FRIDAY: [usize; 3] = [18, 36, 67];
pub type Place = (usize, usize);
pub fn valid((s, a): Place) -> bool {
    (1..=114).contains(&s) && (1..=COUNTS[s - 1]).contains(&a)
}
pub fn jump(s: &str, current: usize) -> Option<Place> {
    let t = digits(s);
    if !t
        .split(':')
        .all(|v| (1..=3).contains(&v.trim().len()) && v.trim().bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let (n, v) = match t.split_once(':') {
        Some((n, v)) => (n.trim().parse().ok()?, v),
        None => (current, t.as_str()),
    };
    let p = (n, v.trim().parse().ok()?);
    valid(p).then_some(p)
}

// The first 114 offsets map chapters to rows. Following offsets index UTF-8 slices.
const INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/offsets"));
const TEXT: &str = include_str!(concat!(env!("OUT_DIR"), "/text"));
pub fn verify() -> bool {
    Sha256::new()
        .chain_update(INDEX)
        .chain_update(TEXT)
        .finalize()[..]
        == include_bytes!(concat!(env!("OUT_DIR"), "/digest"))[..]
}
fn offset(i: usize) -> usize {
    u32::from_le_bytes(INDEX[i * 4..i * 4 + 4].try_into().unwrap()) as usize
}
fn field(i: usize) -> &'static str {
    &TEXT[offset(114 + i)..offset(115 + i)]
}
pub fn arabic(s: usize) -> &'static str {
    field(2 * (s - 1))
}
pub fn opening(s: usize) -> &'static str {
    field(2 * s - 1)
}
pub fn verse((s, a): Place, k: usize) -> &'static str {
    field(228 + (offset(s - 1) + a - 1) * 3 + k)
}
pub fn search(query: &str) -> Vec<(Place, usize)> {
    let q = fold(query);
    let mut hits = Vec::new();
    if q.is_empty() {
        return hits;
    }
    let mut i = 228 + 6236 * 3;
    for (s, &count) in COUNTS.iter().enumerate() {
        for a in 1..=count {
            if let Some(k) = (0..3).find(|k| field(i + k).contains(&q)) {
                hits.push(((s + 1, a), k))
            }
            i += 3;
        }
    }
    hits
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: u32,
    pub font: u32,
    pub system: bool,
    pub size: i32,
    pub spacing: f64,
    pub width: i32,
    pub auto_width: Option<bool>,
    pub en_size: i32,
    pub flow: bool,
    pub offset: i32,
    pub english: bool,
    pub roman: bool,
    pub collapsed: bool,
}
impl Settings {
    pub fn adaptive(&self) -> bool {
        // Adopt auto sizing for the old default, preserving custom widths.
        self.auto_width.unwrap_or(self.width == 820)
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: 0,
            font: 0,
            system: false,
            size: 30,
            spacing: 2.15,
            width: 820,
            auto_width: None,
            en_size: 15,
            flow: false,
            offset: 0,
            english: false,
            roman: false,
            collapsed: false,
        }
    }
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Backup {
    pub format: String,
    pub bookmarks: BTreeSet<String>,
    pub months: BTreeMap<String, BTreeSet<usize>>,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct State {
    // Only the locked reader writes this profile. Never persist the cache itself.
    #[serde(skip)]
    pub last_saved: Option<(i64, Vec<u8>)>,
    #[cfg(feature = "sqlite")]
    #[serde(skip)]
    pub database: std::cell::OnceCell<rusqlite::Connection>,
    pub options: Settings,
    pub place: Place,
    pub progress: Backup,
    pub daily: Option<Daily>,
    pub back: Vec<Visit>,
    pub forward: Vec<Visit>,
    pub activity: BTreeMap<String, BTreeSet<usize>>,
    pub wpm: usize,
    pub positions: BTreeMap<usize, (String, Place)>,
    #[serde(skip)]
    pub recovered: bool,
    pub date: String,
    pub friday: BTreeSet<usize>,
}
pub fn dir() -> PathBuf {
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .expect("LOCALAPPDATA missing");
    #[cfg(unix)]
    let root = std::env::var_os("XDG_DATA_HOME")
        .filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("Set HOME or XDG_DATA_HOME"))
                .join(".local/share")
        });
    root.join(if cfg!(feature = "sqlite") {
        "org.offline.QuranReader.Minimal.SQLite"
    } else {
        "org.offline.QuranReader.Minimal"
    })
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
impl State {
    pub fn load() -> Result<Self> {
        let mut s = crate::profile::load(&dir())?;
        if !valid(s.place) {
            s.place = (1, 1)
        }
        s.options.theme = s.options.theme.min(2);
        s.options.font = s.options.font.min(7);
        s.options.size = s.options.size.clamp(19, 46);
        s.options.en_size = s.options.en_size.clamp(12, 22);
        s.options.spacing = s.options.spacing.clamp(1.5, 2.8);
        s.options.width = s.options.width.clamp(560, 1400);
        s.options.offset = s.options.offset.clamp(-2, 2);
        s.friday.retain(|v| FRIDAY.contains(v));
        s.progress.format = "quran-reader-progress-v1".into();
        s.progress.bookmarks.retain(|k| parse_key(k).is_some());
        for stack in [&mut s.back, &mut s.forward] {
            stack.retain(|v| valid(v.place));
            stack.truncate(50);
        }
        s.refresh();
        Ok(s)
    }
    pub fn save(&mut self) -> Result<()> {
        self.save_in(&dir(), riyadh())
    }
    pub fn save_in(&mut self, root: &Path, day: i64) -> Result<()> {
        let bytes = serde_json::to_vec(&self)?;
        if self
            .last_saved
            .as_ref()
            .is_some_and(|(date, old)| *date == day && old == &bytes)
        {
            return Ok(());
        }
        crate::profile::save(root, self, day, &bytes)?;
        self.last_saved = Some((day, bytes));
        Ok(())
    }
    pub fn refresh(&mut self) {
        let date = riyadh().to_string();
        if self.date != date {
            self.date = date;
            self.friday.clear()
        }
    }
    pub fn import(&mut self, path: &Path) -> Result<(usize, usize)> {
        use std::io::Read;
        let f = fs::File::open(path)?;
        ensure!(f.metadata()?.is_file(), "Choose a regular JSON file");
        let mut bytes = vec![];
        f.take(2_000_001).read_to_end(&mut bytes)?;
        self.merge(&bytes)
    }
    pub fn merge(&mut self, data: &[u8]) -> Result<(usize, usize)> {
        ensure!(data.len() <= 2_000_000, "File exceeds 2 MB");
        let b: Backup = serde_json::from_slice(data)?;
        ensure!(
            b.format == "quran-reader-progress-v1"
                && b.bookmarks.iter().all(|k| parse_key(k).is_some()),
            "Invalid backup or verse"
        );
        for (k, days) in &b.months {
            ensure!(
                k.split_once('-')
                    .is_some_and(|(y, m)| (3..=4).contains(&y.len())
                        && y.bytes().all(|c| c.is_ascii_digit())
                        && m.len() == 2
                        && m.parse::<usize>().is_ok_and(|n| (1..=12).contains(&n)))
                    && days.iter().all(|d| (1..=30).contains(d)),
                "Invalid month or day"
            );
        }
        let old = self.progress.bookmarks.len();
        self.progress.bookmarks.extend(b.bookmarks);
        let mut added = 0;
        for (k, days) in b.months {
            let set = self.progress.months.entry(k).or_default();
            let n = set.len();
            set.extend(days);
            added += set.len() - n
        }
        Ok((self.progress.bookmarks.len() - old, added))
    }
}
pub fn parse_key(k: &str) -> Option<Place> {
    let p = jump(k, 0)?;
    (key(p) == k).then_some(p)
}
pub fn key((s, a): Place) -> String {
    format!("{s}:{a}")
}
fn riyadh() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        + 10800)
        / 86400
}
pub fn hijri(offset: i32) -> (usize, String, String) {
    let h = Date::from_rata_die(
        icu_calendar::types::RataDie::new(719163 + riyadh() + i64::from(offset)),
        Hijri::new_umm_al_qura(),
    );
    let y = h.year().extended_year();
    let m = h.month().ordinal;
    let day = h.day_of_month().0 as usize;
    let name = [
        "Muharram",
        "Safar",
        "Rabi I",
        "Rabi II",
        "Jumada I",
        "Jumada II",
        "Rajab",
        "Sha'ban",
        "Ramadan",
        "Shawwal",
        "Dhu al-Qidah",
        "Dhu al-Hijjah",
    ][m as usize - 1];
    (day, format!("{y}-{m:02}"), format!("{day} {name} {y} AH"))
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Visit {
    pub place: Place,
    pub daily: Option<Daily>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Daily {
    pub day: usize,
    pub month: String,
    pub repeated: bool,
}

pub fn daily_count(day: usize, p: Place) -> Option<(usize, usize)> {
    let &[first, last] = PORTIONS.get(day.checked_sub(1)?)?;
    let (s, a) = p;
    if !valid(p) || (s != 1 && !(first..=last).contains(&s)) {
        return None;
    }
    let total = COUNTS[0] + COUNTS[first - 1..last].iter().sum::<usize>();
    let current = if s == 1 {
        a
    } else {
        COUNTS[0] + COUNTS[first - 1..s - 1].iter().sum::<usize>() + a
    };
    Some((current, total))
}

impl State {
    pub fn pace(&self) -> usize {
        match self.wpm {
            60 | 90 | 120 | 150 | 180 => self.wpm,
            _ => 90,
        }
    }
    pub fn stats(&self, month: &str) -> (usize, usize, usize) {
        let done = self.progress.months.get(month);
        let mut verses = 0;
        for d in 1..=30 {
            if done.is_some_and(|days| days.contains(&d)) {
                verses += daily_count(d, (1, 1)).unwrap().1;
            } else if let Some(p) = self.resume(d, month) {
                verses += daily_count(d, p).unwrap().0;
            }
        }
        (
            done.map_or(0, BTreeSet::len),
            verses,
            self.activity.get(month).map_or(0, BTreeSet::len),
        )
    }
    pub fn resume(&self, day: usize, month: &str) -> Option<Place> {
        let (saved, p) = self.positions.get(&day)?;
        (saved == month && daily_count(day, *p).is_some()).then_some(*p)
    }
}

pub fn portion(d: usize) -> String {
    let [a, b] = PORTIONS[d - 1];
    if a == b {
        format!("1 Al-Fatihah + {a} {}", NAMES[a - 1])
    } else {
        format!("1 Al-Fatihah + {a}-{b}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corpus() {
        assert!(verify());
        for (i, &n) in COUNTS.iter().enumerate() {
            assert_eq!(opening(i + 1).is_empty(), matches!(i, 0 | 8));
            for a in 1..=n {
                for k in 0..3 {
                    assert!(!verse((i + 1, a), k).is_empty())
                }
            }
        }
        for q in ["mercy", "الرَّحْمَن", "bismillah"] {
            assert!(!search(q).is_empty())
        }
        assert_eq!(jump("۲:٢٥٥", 1), Some((2, 255)));
        assert_eq!(jump("2:287", 1), None);
    }
    #[test]
    fn merge() {
        let mut s = State::default();
        let data=br#"{"format":"quran-reader-progress-v1","bookmarks":["2:255"],"months":{"1448-01":[1,2]}}"#;
        assert_eq!(s.merge(data).unwrap(), (1, 2));
        assert_eq!(s.merge(data).unwrap(), (0, 0));
        assert!(s
            .merge(
                br#"{"format":"quran-reader-progress-v1","bookmarks":["1:1","2:287"],"months":{}}"#
            )
            .is_err());
        assert_eq!(s.progress.bookmarks.len(), 1);
    }
}
