# Quran Reader Minimal

[![Release](https://img.shields.io/github/v/release/Hamed0055/quran-minimal?label=release)](https://github.com/Hamed0055/quran-minimal/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Hamed0055/quran-minimal/total)](https://github.com/Hamed0055/quran-minimal/releases)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-203fa9)](#downloads-and-supported-platforms)
[![MIT](https://img.shields.io/badge/code-MIT-26745a)](LICENSE)

**[Read online](https://hamed0055.github.io/quran-minimal/reader.html)** · [English website](https://hamed0055.github.io/quran-minimal/) · [الموقع بالعربية](https://hamed0055.github.io/quran-minimal/ar/) · [دليل الاستخدام](README.ar.md)

Read all 114 surahs and 6,236 verses offline on x86-64 Linux (Wayland) and Windows 10 or 11. The native Rust application shares its text renderer and reading tools across platforms. Arabic, English, transliteration and the default fonts are embedded in the executable. Reading and search work without an account or network connection.

Prefer a browser? Open the [web reader](https://hamed0055.github.io/quran-minimal/reader.html) or choose **Save offline HTML** on the [website](https://hamed0055.github.io/quran-minimal/). The single file includes all three text layers and fonts. Browser storage and desktop profiles are separate.

## Downloads and supported platforms

[Release v1.1.0-3](https://github.com/Hamed0055/quran-minimal/releases/tag/v1.1.0-3) ships Quran Reader Minimal 1.1.0. The Arch and Debian package revision numbers are independent. Standard downloads use local JSON profiles.

| Tested platform | Download | Install |
| --- | --- | --- |
| Debian 12 Bookworm and 13 Trixie, amd64 | [Debian package](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/quran-minimal_1.1.0-1_amd64.deb) | [APT instructions](#install-on-debian) |
| Arch Linux x86-64 | [Pacman package](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/quran-minimal-1.1.0-3-x86_64.pkg.tar.zst) | [Pacman instructions](#install-on-arch-linux) |
| Windows 10 and 11 x64 | [Portable ZIP](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/QuranMinimal-Windows-x64.zip) or [standalone EXE](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/QuranMinimal.exe) | [Windows instructions](#windows-10-and-11-x64) |

All Linux builds require a **Wayland session with XDG Shell**. Run `echo "$XDG_SESSION_TYPE"` in a desktop terminal to check for `wayland`. Ubuntu and Linux Mint on amd64 may run the Debian package under Wayland, but have not been tested. The project owner tested the EXE on a Windows 10 computer. Windows 11 was tested in a virtual machine. There are no ARM or 32-bit builds.

Other Linux downloads include the [portable x86-64 build](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/quran-minimal-1.1.0-linux-x86_64.tar.gz), the [optional SQLite trial](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/quran-minimal-sqlite-1.1.0-linux-x86_64.tar.gz) and the [Arch source package](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/quran-minimal-1.1.0-3.src.tar.gz). Extract a portable archive into a new directory, verify its contents with `sha256sum -c SHA256SUMS` inside the extracted folder and run `./quran-minimal` or `./quran-minimal-sqlite`. The [SQLite trial](#optional-sqlite-trial-on-linux) stores progress separately.

Download [SHA256SUMS](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/SHA256SUMS) alongside your package. Check that the chosen file reports `OK` before installation. Close the reader before upgrading. Keep the profile directory to retain progress.

## Desktop preview

[![Al-Fatihah in Arabic with the English translation and surah library](docs/reader.png)](https://hamed0055.github.io/quran-minimal/reader.html)

[View the compact 4:3 layout with a long verse](docs/verse.png). In a [Full HD Linux test](PERFORMANCE.md), the reader process used about 8 MiB of resident memory. Graphics buffers and the compositor use additional memory.

## Install on Debian

From the download directory, run the following commands.

```bash
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install ./quran-minimal_1.1.0-1_amd64.deb
/usr/bin/quran-minimal --verify
```

Launch **Quran Reader Minimal** from the applications menu or run `/usr/bin/quran-minimal`. Remove the package with `sudo apt remove quran-minimal`. Your reading profile stays in place.

See the [Debian build instructions](packaging/debian/README.md) and [container test report](https://github.com/Hamed0055/quran-minimal/releases/download/v1.1.0-3/debian-validation.txt). Debian 12 and 13 were tested in Docker with Weston, including offline launch, bookmark creation, progress transfer and removal.

## Install on Arch Linux

Run these commands from the download directory. For an existing Pacman installation, the same command upgrades the package.

```bash
sha256sum --check --ignore-missing SHA256SUMS
sudo pacman -U ./quran-minimal-1.1.0-3-x86_64.pkg.tar.zst
/usr/bin/quran-minimal --verify
```

Launch **Quran Reader Minimal** from the applications menu. If you previously used `./run.sh install`, see the [per-user installation notes](#arch-linux-11) to avoid shadowing the packaged executable.

## Windows 10 and 11 x64

To check the download in PowerShell, compare the two hashes below. They should match exactly apart from letter case.

```powershell
Get-FileHash .\QuranMinimal-Windows-x64.zip -Algorithm SHA256
Select-String -Path .\SHA256SUMS -SimpleMatch 'QuranMinimal-Windows-x64.zip'
```

Extract `QuranMinimal-Windows-x64.zip` and open `Quran Reader Minimal\QuranMinimal.exe`. The portable build uses the native Windows title bar, keyboard, mouse and clipboard. It does not require an installer, a browser, Wine or an internet connection. The EXE is unsigned.

The Windows profile lives in `%LOCALAPPDATA%\org.offline.QuranReader.Minimal`. The standard build uses JSON. Use **Aa > Export progress** and **Import progress** with absolute file paths to transfer bookmarks and completed days between computers. Settings and active reading positions stay local.

To cross-compile from Linux, install LLVM-MinGW, zip and Rust with the `x86_64-pc-windows-gnullvm` standard library. Put the LLVM-MinGW binaries on PATH and run `./packaging/windows/build.sh`. If the target standard library is unavailable, use a nightly compiler with rust-src and run `BUILD_STD=1 ./packaging/windows/build.sh`. The script embeds the app icon and writes the archive under `dist/`.

## Build from source on Linux

Use a Wayland session with XDG Shell and shared memory. On Arch Linux install `base-devel`, `rust`, `git` and `desktop-file-utils` first. Cargo needs network access on the first build unless the locked dependencies are cached.

```bash
git clone https://github.com/Hamed0055/quran-minimal.git
cd quran-minimal
./run.sh run
```

Run `./run.sh install` to add **Quran Reader Minimal** to your desktop menu and install `~/.local/bin/quran-minimal`. For a system package, see [Arch Linux](#arch-linux-11). Choose one installation method to avoid duplicate launchers.

## Reading and navigation

- **Reading view** shows Arabic on the right and English on the left on wide screens. Narrow windows stack the text. Toggle English and Roman transliteration independently. Choose continuous Arabic or separate verse blocks. Focus mode hides the library and extra controls.
- **Library** filters surahs by number, Arabic name or Latin name. Search all three text layers, select a match to reveal its layer, or enter a reference such as `2:255`. A single number jumps to a verse in the current surah. Western, Arabic-Indic and Persian digits work.
- **Bookmarks and copying** work from the reading view. Click a verse number to save or remove it. Drag across lines in one verse and language to copy the selection in reading order.
- **Reading tools** under **Aa** include help, pronunciation guidance, progress transfer and source notices. Choose Modus Operandi, Calm light or Night. Adjust Arabic and English sizes separately, change line spacing, and switch between automatic and manual reading width.
- **Typefaces** include Noto Kufi Arabic, Kawkab Mono and Noto Sans Arabic. Local options include Cascadia Mono, Noto Naskh Arabic, IBM Plex Sans Arabic, DejaVu Sans and System Arabic. Set `QURAN_ARABIC_FONT` to a font file for System Arabic. Embedded fonts provide fallback glyphs.

The window requests maximization. At 1920x1080 and scale 1 the library uses 260 pixels and the centered reading column uses 1328 pixels. Auto width follows the available space on 16:9, 16:10 and 4:3 displays. Below 850 logical pixels the library opens separately. Use the square button to restore the window, drag the header to move it and drag an edge to resize it. Use Aa for settings.

| Input | Action |
| --- | --- |
| Arrows, Page Up/Down, space, wheel | Move through verses or page through a long verse |
| G or Ctrl+F | Search Arabic, English or Roman text, or enter a reference such as 2:255 |
| Ctrl+Left, Ctrl+Right | Go back or forward after a jump |
| U | Undo a new completion on its summary screen |
| Home | Go to the first verse of the current surah |
| L or / | Find a surah |
| Enter, Esc | Open first visible result, close panel |
| E, R | Toggle English and pronunciation independently |
| F, S, H | Focus, settings, help |
| + or - | Change Arabic size |
| B or verse number, M | Toggle bookmark, browse bookmarks |
| C or Ctrl+C | Copy current Arabic or selection |
| Drag over lines of one verse and layer | Copy selected lines in logical order |
| P | Open the monthly plan |
| Q | Quit from the reading view |

Scroll within panels for more choices. The pronunciation guide is approximate.

## Reading history

Use **Ctrl+Left** after a search, bookmark, library jump or plan change. **Ctrl+Right** goes forward. Ordinary verse steps do not fill the history. A new jump clears the forward stack. **Aa > Reading history** lists recent locations and offers **Clear history**. Up to 50 jumps persist locally. Back and forward can restore an active daily portion in the same month.

## Daily reading

Open **All 30 days** with **P**, or choose **Read portion** in the sidebar. Each day starts with all seven verses of Al-Fatihah and continues directly to its assigned surah or range. For example, Day 30 moves from 1:7 to 98:1. Previous takes you back across that boundary.

The footer shows a progress bar and a current-total verse counter. On Day 1, `8-293` means the first verse of Al-Baqarah. The plan lists each day's counter, check mark and the monthly total. Use **Return** to leave early. Unfinished days resume independently on this device within the same Hijri month.

Reaching the final verse marks the day complete and leaves the verse visible. **Done** or **Next** opens the summary. Enter or Esc returns to reading and P opens the plan. **Read again** restarts a completed day without counting it twice.

The Umm al-Qura calendar follows Riyadh. Adjust the displayed Hijri date by up to two days in either direction under **Aa**. Day 30 remains available separately in shorter months.

### Time, statistics and undo

The daily footer estimates minutes left from Arabic words in the current and remaining verses, rounded up. The estimate disappears at completion. Open **Plan > Monthly statistics and undo** or use **Aa**. Click **Reading pace** to cycle through 60, 90, 120, 150 and 180 Arabic words per minute. The default is 90. Translation and pronunciation time are excluded.

The current Hijri month shows completed portions, verses reached in the plan, and distinct dates with verse navigation. The verse total combines completed portions with saved positions in unfinished ones, including Al-Fatihah for each portion. Moving backward in an unfinished portion can reduce this count. Rereads do not inflate it. Active dates are recorded locally starting in 1.1.0.

Choose **Undo** or press **U** on a new completion summary. To correct an earlier completion in this month, select its day in statistics and confirm. Both paths reopen the penultimate verse. Advancing to the last verse marks the portion complete again.

## Friday reading

Choose **Friday** to read Al-Kahf, Ya-Sin and Al-Mulk. **Complete** marks the current surah and moves to the next unfinished one. Finishing all three restores your ordinary reading place. **Return** leaves early. Friday checks reset at Riyadh midnight.

## Local data and backups

Automatic recovery works offline. On a changed save the reader keeps the prior profile in `previous.json`. It also keeps up to seven `daily-*.json` snapshots taken at the first save of each Riyadh day. If the profile is missing or unreadable, the reader tries the previous copy and then the newest readable snapshot. It preserves damaged data as `damaged-*.json` and shows a recovery notice. If none are usable it stops without resetting progress. For manual recovery, close the reader, keep a copy of the current profile, then copy the desired snapshot to `state.json`.

These files contain local history and settings. Clearing navigation history affects the active profile. Older snapshots can retain those entries until rotation. Use export for a separate copy of bookmarks and monthly completions on another device.

On Linux the profile is `$XDG_DATA_HOME/org.offline.QuranReader.Minimal`, normally under `~/.local/share`. Close the reader before using progress commands. Import validates the complete quran-reader-progress-v1 backup and merges bookmarks and monthly history. Device settings, current verse, unfinished day positions and Friday marks stay local. Only one instance can use the profile at a time. Export requires a new filename. The Aa menu also accepts absolute paths.

```bash
quran-minimal --version
quran-minimal ۲:٢٥٥
quran-minimal --export "$HOME/reading-backup.json"
quran-minimal --import "$HOME/reading-backup.json"
quran-minimal --verify
quran-minimal --notices
```

## Linux build and portable export

Use current stable Rust with the x86_64-unknown-linux-gnu target, static glibc development archives, Cargo, a C linker, Bash and binutils. The first build needs access to the locked crates unless cached. Code - OSS tasks call the same script.

```bash
./run.sh build
./run.sh test
./run.sh install
./run.sh export
(cd dist && sha256sum -c SHA256SUMS)
cargo test --locked --release workloads -- --ignored --nocapture
```

The archive is dist/quran-minimal.tar.gz. Extract to a new directory and run `sha256sum -c SHA256SUMS` there. To roll back, close the app and move only `~/.local/bin/quran-minimal`, `$XDG_DATA_HOME/icons/org.offline.QuranReader.Minimal.png` and `$XDG_DATA_HOME/applications/org.offline.QuranReader.Minimal.desktop` out of those directories. If XDG_DATA_HOME is unset, use ~/.local/share. Keep the profile for future use.

See [performance measurements](PERFORMANCE.md) for Full HD rendering and memory tests. Run `quran-minimal --verify` to check the embedded text and index. Use `--notices` to print the bundled source notices.

## License and sources

The original application code and documentation are available under the [MIT License](LICENSE). The bundled texts and fonts retain their own terms. See [third-party notices](assets/NOTICE.txt) for attribution and redistribution conditions.

| Material | Terms |
| --- | --- |
| Tanzil Arabic text | CC BY 3.0 with Tanzil verbatim distribution conditions |
| ClearQuran English translation | CC BY-ND 4.0 |
| Roman transliteration | CC BY-SA 4.0 |
| Bundled fonts | SIL Open Font License 1.1 |

The build pins all three editions and creates an indexed UTF-8 table for 114 surahs and 6,236 numbered verses. Search keys are normalized separately. Arabic text copyright [Tanzil Project](https://tanzil.net). English translation by Talal Itani, [ClearQuran](https://clearquran.com). Roman transliteration by [Risan and quran-json contributors](https://quran-json.risanb.com/#transliteration). Modus Operandi palette by Protesilaos Stavrou. See assets/NOTICE.txt in the source or NOTICE.txt in the archive.

## Arch Linux 1.1

Build the package from the checkout as a regular user. Run the installation command from the repository root.

```bash
./packaging/arch/build.sh
sudo pacman -U ./dist/quran-minimal-1.1.0-3-x86_64.pkg.tar.zst
/usr/bin/quran-minimal --version
/usr/bin/quran-minimal --verify
```

Launch Quran Reader Minimal from the menu or run `/usr/bin/quran-minimal`. The package keeps the existing Minimal profile. If you installed a per-user copy previously, close it and move its binary and desktop entry to a backup directory so they no longer shadow the packaged version. Leave the profile in place. Remove the system package with `sudo pacman -R quran-minimal`.

To rebuild from the Arch source package, extract it and run `makepkg --check` in the directory containing PKGBUILD. Cargo needs cached crates or network access during the build. The installed app runs offline.

## Optional SQLite trial on Linux

Build with `cargo build --release --locked --features sqlite`. The resulting binary is `target/x86_64-unknown-linux-gnu/release/quran-minimal`. Check `--version` for the SQLite trial label. Standard builds still use JSON.

The trial reads the standard state.json on first use and saves independently to org.offline.QuranReader.Minimal.SQLite under the same data directory. It keeps two transactional revisions of bookmarks, monthly completions, activity and plan positions, with remaining settings and navigation in the profile document. The monthly_totals view exposes completed portions by month. Seven daily JSON snapshots provide recovery outside the database. Close the trial before copying its files. The two builds do not sync. Use progress export and import for bookmarks and completed days.
