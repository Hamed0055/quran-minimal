#!/usr/bin/env bash
set -euo pipefail
cargo test --release --locked
cargo build --release --locked
bin="$PWD/target/x86_64-unknown-linux-gnu/release/quran-minimal"
if readelf -d "$bin" | grep 'NEEDED'; then echo "Unexpected dynamic dependency" >&2; exit 1; fi
profile=$(mktemp -d)
trap 'rm -rf -- "$profile"' EXIT
export XDG_DATA_HOME="$profile/data"
env -i PATH=/nonexistent "$bin" --verify
printf '%s\n' '{"format":"quran-reader-progress-v1","bookmarks":["2:255"],"months":{"1448-01":[30]}}' >"$profile/input"
"$bin" --import "$profile/input"
"$bin" --export "$profile/saved"
XDG_DATA_HOME="$profile/new" "$bin" --import "$profile/saved" | grep -Fx 'Added 1 bookmarks and 1 days'
if "$bin" 2:287 2>"$profile/error"; then exit 1; fi
grep -q "Expected surah" "$profile/error"
"$bin" --notices >"$profile/notices"
cmp assets/NOTICE.txt "$profile/notices"
