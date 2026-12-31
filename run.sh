#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")"
export CARGO_TARGET_DIR="$PWD/target"
bin="$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/quran-minimal"
mode=${1:-run}
case "$mode" in
    test) exec ./tests/check.sh ;;
    run|build|install|export) ;;
    *) echo 'Usage: ./run.sh [run|build|install|export|test]' >&2; exit 2 ;;
esac
cargo build --locked --release
case "$mode" in
    build) exit 0 ;;
    run) exec "$bin" ;;
    install)
        path="$HOME/.local/bin/quran-minimal"
        data="${XDG_DATA_HOME:-$HOME/.local/share}"
        menu="$data/applications"
        icon="$data/icons/org.offline.QuranReader.Minimal.png"
        install -Dm644 assets/quran-minimal-icon.png "$icon"
        mkdir -p "$(dirname "$path")" "$menu"
        install -m755 "$bin" "$path"
        entry="$menu/org.offline.QuranReader.Minimal.desktop"
        launch="\"$path\""
        term=false
        cat >"$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Quran Reader Minimal
Comment=Offline Arabic reading, search and daily portions
Exec=$launch
Icon=$icon
Terminal=$term
Categories=Education;Literature;
Keywords=Quran;Arabic;Reading;
DESKTOP
        if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$entry"; fi
        if command -v update-desktop-database >/dev/null; then update-desktop-database "$menu"; fi
        echo "Installed $path and $entry"
        ;;
    export)
        mkdir -p dist
        install -m755 "$bin" dist/quran-minimal
        (cd dist && cp ../assets/NOTICE.txt ../LICENSE ../README.md . && sha256sum quran-minimal NOTICE.txt LICENSE README.md >SHA256SUMS && tar -czf quran-minimal.tar.gz quran-minimal NOTICE.txt LICENSE README.md SHA256SUMS)
        ;;
esac
