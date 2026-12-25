#!/bin/zsh
# Build an installer to share: scripts/release.sh mac | windows
# Local folder names are kept out of the program (--remap-path-prefix).
# Windows, built from a Mac, needs: rustup target x86_64-pc-windows-gnullvm, llvm-mingw and makensis on PATH,
# and FFmpeg's win64 LGPL shared build (ffmpeg.exe, ffprobe.exe and the DLLs) in vendor/ffmpeg-windows. WebView2Loader.dll (from the webview2-com-sys crate) is in vendor/webview2.
set -e
cd "${0:A:h}/.."
# RUSTFLAGS splits on spaces and this folder may contain one, so pass the encoded form.
enc() { local a=("--remap-path-prefix=$PWD=keo-studio" "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" "--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup" "$@"); export CARGO_ENCODED_RUSTFLAGS="${(pj:\x1f:)a}"; }
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-5} CI=true LC_ALL=en_US.UTF-8 # makensis crashes without a UTF-8 locale
case "$1" in
  mac)
    enc; npx --prefix ui tauri build --bundles app
    V=$(sed -n 's/.*"version": "\([0-9.]*\)", "identifier".*/\1/p' src-tauri/tauri.conf.json); mkdir -p releases
    python3 packaging/mac/make_dmg.py "target/release/bundle/macos/KEO Studio.app" "releases/KEO Studio $V (Mac, Apple silicon).dmg" ;;
  windows)
    T=x86_64_pc_windows_gnullvm P=x86_64-w64-mingw32
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=$P-clang CC_$T=$P-clang CXX_$T=$P-clang++ AR_$T=$P-ar
    # Every 64-bit PC able to run Windows 10 or 11 today has these instructions.
    enc -Ctarget-feature=+crt-static -Ctarget-cpu=x86-64-v2
    npx --prefix ui tauri build --target x86_64-pc-windows-gnullvm --bundles nsis ;;
  *) echo "usage: scripts/release.sh mac | windows"; exit 1 ;;
esac
