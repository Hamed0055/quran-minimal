#!/usr/bin/env bash
# Cross-build a native x86-64 Windows GUI with LLVM-MinGW.
set -euo pipefail
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")/../.."
target=x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p "$CARGO_TARGET_DIR"
stage=$(mktemp -d "$CARGO_TARGET_DIR/windows.XXXXXXXX")
echo '1 ICON "assets/windows.ico"' > "$stage/icon.rc"
x86_64-w64-mingw32-windres -I "$PWD" "$stage/icon.rc" -O coff -o "$stage/icon.o"
flags=()
if [[ ${BUILD_STD:-0} == 1 ]]; then flags=(-Z "build-std=std,panic_abort"); fi
cargo rustc "${flags[@]}" --target "$target" --release --locked -- -C "link-arg=$stage/icon.o"
dest="$PWD/dist/windows/Quran Reader Minimal"
mkdir -p "$dest"
install -m755 "$CARGO_TARGET_DIR/$target/release/quran-minimal.exe" "$dest/QuranMinimal.exe"
cp LICENSE assets/NOTICE.txt packaging/windows/README.txt "$dest/"
(cd dist/windows && zip -q -FS ../QuranMinimal-Windows-x64.zip "Quran Reader Minimal/"{QuranMinimal.exe,LICENSE,NOTICE.txt,README.txt})
