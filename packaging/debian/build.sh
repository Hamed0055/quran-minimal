#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")/../.."
./run.sh test
bin="$PWD/target/x86_64-unknown-linux-gnu/release/quran-minimal"
version=$("$bin" --version)
[[ $version =~ ^quran-minimal\ ([0-9]+\.[0-9]+\.[0-9]+)$ ]]
version=${BASH_REMATCH[1]}-1
id=org.offline.QuranReader.Minimal
mkdir -p dist
stage=$(mktemp -d "$PWD/dist/deb.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
root=$stage/root
install -Dm755 "$bin" "$root/usr/bin/quran-minimal"
install -Dm644 "packaging/arch/$id.desktop" "$root/usr/share/applications/$id.desktop"
install -Dm644 assets/quran-minimal-icon.png "$root/usr/share/pixmaps/$id.png"
doc=$root/usr/share/doc/quran-minimal
install -Dm644 packaging/debian/README.md "$doc/README.md"
cat LICENSE assets/NOTICE.txt >"$doc/copyright"
gzip -n -9 -c README.md >"$doc/README.upstream.md.gz"
mkdir -p "$root/DEBIAN"
(cd "$root"; find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum >DEBIAN/md5sums)
cat >"$root/DEBIAN/control" <<CONTROL
Package: quran-minimal
Version: $version
Architecture: amd64
Section: education
Priority: optional
Maintainer: Hamed0055 <178410172+Hamed0055@users.noreply.github.com>
Homepage: https://github.com/Hamed0055/quran-minimal
Installed-Size: $(du -sk --apparent-size "$root/usr" | cut -f1)
Description: Offline Quran reader for Wayland desktops
 Read Arabic, English and transliteration with embedded fonts, search,
 bookmarks, daily portions, local backups and monthly reading statistics.
 A Wayland session with XDG Shell is required for the graphical reader.
CONTROL
chmod 755 "$root" "$root/DEBIAN"
chmod 644 "$root"/DEBIAN/* "$doc"/*
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || date +%s)}
deb="dist/quran-minimal_${version}_amd64.deb"
if command -v dpkg-deb >/dev/null; then
    dpkg-deb --root-owner-group -Zxz --build "$root" "$stage/package.deb"
    dpkg-deb --info "$stage/package.deb" >/dev/null
else
    docker run --rm --network none --security-opt no-new-privileges \
        -e SOURCE_DATE_EPOCH --mount "type=bind,src=$root,dst=/package,readonly" \
        debian:bookworm-slim sh -ec '
            dpkg-deb --root-owner-group -Zxz --build /package /tmp/reader.deb >&2
            dpkg-deb --info /tmp/reader.deb >/dev/null
            cat /tmp/reader.deb
        ' >"$stage/package.deb"
fi
mv "$stage/package.deb" "$deb"
sha256sum "$deb"
