#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")/../.."
version=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
name=quran-minimal-$version
mkdir -p dist
stage=$(mktemp -d "$PWD/dist/arch.XXXXXXXX")
cp packaging/arch/PKGBUILD "$stage/"
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' \
    --transform="s,^,$name/," -cf - .cargo/config.toml Cargo.toml Cargo.lock build.rs \
    assets src tests README.md LICENSE run.sh packaging/arch/*.desktop | gzip -n >"$stage/$name.tar.gz"
cd "$stage"
if [[ ${1:-} == --checksum ]]; then
    sha256sum "$name.tar.gz"
    exit
fi
export PKGDEST="$stage" SRCPKGDEST="$stage" SRCDEST="$stage"
makepkg --check --noconfirm
makepkg --source
cp -- ./*.pkg.tar.zst ./*.src.tar.* ../
