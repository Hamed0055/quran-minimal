# Quran Reader Minimal for Debian

Use an amd64 computer with a Wayland desktop and XDG Shell. The reader runs offline and includes its fonts and text. An X11-only desktop needs a Wayland session to launch the GUI.

Download the package and SHA256SUMS into the same folder. From that folder, run the following commands.

```bash
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install ./quran-minimal_1.1.0-1_amd64.deb
/usr/bin/quran-minimal --verify
```

Launch **Quran Reader Minimal** from the applications menu or run `/usr/bin/quran-minimal`. Press **G** to search, **P** for daily portions or **H** for help.

Close the reader before upgrading. Bookmarks, settings and progress are local to the user in `$XDG_DATA_HOME/org.offline.QuranReader.Minimal` or `~/.local/share/org.offline.QuranReader.Minimal`. To remove the package, run `sudo apt remove quran-minimal`. Your profile stays in place.

## Building from source

Use the Rust toolchain and build dependencies described in the upstream README, plus dpkg-deb or Docker with access to debian:bookworm-slim. Run `./packaging/debian/build.sh` from the repository root. It runs the release tests and creates the amd64 package under `dist/`.
