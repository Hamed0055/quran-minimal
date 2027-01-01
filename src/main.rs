#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod canvas;
mod fold;
mod model;
#[cfg_attr(windows, path = "windows.rs")]
mod platform;
mod profile;
mod reference;
mod render;
mod ui;
use anyhow::{ensure, Result};
use model::*;
fn main() -> Result<()> {
    let result = start();
    #[cfg(windows)]
    if let Err(e) = &result {
        platform::report(&format!("{e:#}"));
    }
    result
}
fn start() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let arg = args.next();
    if matches!(arg.as_deref(), Some("--version" | "-V")) {
        println!(
            "quran-minimal {}{}",
            env!("CARGO_PKG_VERSION"),
            if cfg!(feature = "sqlite") {
                " (SQLite trial)"
            } else {
                ""
            }
        );
        return Ok(());
    }
    if arg.as_deref() == Some("--notices") {
        print!("{}", include_str!("../assets/NOTICE.txt"));
        return Ok(());
    }
    if arg.as_deref() == Some("--verify") {
        ensure!(verify(), "corpus mismatch");
        println!("114 surahs, 6236 verses");
        return Ok(());
    }
    std::fs::create_dir_all(dir())?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir().join("reader.lock"))?;
    lock.try_lock().map_err(|_| {
        anyhow::anyhow!("Close the other minimal reader before accessing this profile")
    })?;
    let mut state = State::load()?;
    if let Some(v) = arg {
        match v.as_str() {
            "--export" => {
                let mut f = std::fs::File::create_new(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("missing filename"))?,
                )?;
                serde_json::to_writer_pretty(&mut f, &state.progress)?;
                return Ok(());
            }
            "--import" => {
                let path = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing filename"))?;
                let (b, d) = state.import(std::path::Path::new(&path))?;
                state.save()?;
                println!("Added {b} bookmarks and {d} days");
                return Ok(());
            }
            _ => {
                state.daily = None;
                state.place = jump(&v, state.place.0).ok_or_else(|| {
                    anyhow::anyhow!(
                        "Expected surah:verse, --verify, --import FILE or --export FILE"
                    )
                })?
            }
        }
    }
    platform::run(ui::Reader::new(state))
}
