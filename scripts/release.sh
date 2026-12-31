#!/bin/zsh
# Build an installer to share: scripts/release.sh previews | mac | windows
# "previews" draws the library's moving previews that go into both installers. Run it again after changing an effect, a transition or the sample photo.
# Then scripts/release.sh publish puts them on GitHub, where installed copies find the update.
# Before publish, scripts/guide-book/build.py makes the guide book PDFs that go with it.
# Updates are signed with ~/.keo-studio-signing/update.key. It is never in this project. Without it installed copies refuse the update, so keep a copy somewhere safe.
# Local folder names are kept out of the program (--remap-path-prefix).
# Windows, built from a Mac, needs: rustup target x86_64-pc-windows-gnullvm, llvm-mingw and makensis on PATH,
# and FFmpeg's win64 LGPL shared build (ffmpeg.exe, ffprobe.exe and the DLLs) in vendor/ffmpeg-windows. WebView2Loader.dll (from the webview2-com-sys crate) is in vendor/webview2.
set -e
cd "${0:A:h}/.."
# Every part has to be there, or the installer would be built without it.
parts() { local f; for f in "$@" vendor/models/{faces.onnx,person-best.onnx,person-fast.onnx,previews.pack,speech.bin,speech-better.bin}; do [[ -s "$f" ]] || { echo "Missing: $f"; exit 1 }; done; }
# RUSTFLAGS splits on spaces and this folder may contain one, so pass the encoded form.
enc() { local a=("--remap-path-prefix=$PWD=keo-studio" "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" "--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup" "$@"); export CARGO_ENCODED_RUSTFLAGS="${(pj:\x1f:)a}"; }
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-5} CI=true LC_ALL=en_US.UTF-8 # makensis crashes without a UTF-8 locale
V=$(sed -n 's/.*"version": "\([0-9.]*\)", "identifier".*/\1/p' src-tauri/tauri.conf.json); mkdir -p releases
signing() { local k="${KEO_UPDATE_KEY:-$HOME/.keo-studio-signing/update.key}"; [[ -f "$k" ]] || { echo "The update key is missing: $k"; exit 1 }; export TAURI_SIGNING_PRIVATE_KEY="$(<"$k")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${KEO_UPDATE_PASSWORD:-}"; }
case "$1" in
  previews)
    rm -f vendor/models/previews.pack "${CARGO_TARGET_DIR:-target}/release/models/previews.pack" # Otherwise only what is missing in it is drawn.
    D=$(mktemp -d); KEO_FFMPEG_DIR="$PWD/vendor/ffmpeg" cargo run --release --example previews -p keo-studio-engine -- "$D"; python3 tools/pack_previews.py "$D" vendor/models/previews.pack; rm -rf "$D" ;;
  mac)
    parts vendor/ffmpeg/{ffmpeg,ffprobe} vendor/speech/{keo-speech,keo-translate}
    KEO_MODELS_DIR="$PWD/vendor/models" cargo run --release --example previews -p keo-studio-engine -- check
    enc; signing; npx --prefix ui tauri build --bundles app
    U="releases/KEO-Studio-$V-Mac-update.tar.gz"; cp "target/release/bundle/macos/KEO Studio.app.tar.gz" "$U"; cp "target/release/bundle/macos/KEO Studio.app.tar.gz.sig" "$U.sig"
    python3 packaging/mac/make_dmg.py "target/release/bundle/macos/KEO Studio.app" "releases/KEO-Studio-$V-Mac.dmg"
    # Otherwise the Mac may open a project with this copy instead of the one in Applications.
    /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$PWD/target/release/bundle/macos/KEO Studio.app" || true ;;
  windows)
    parts vendor/ffmpeg-windows/{ffmpeg.exe,ffprobe.exe,avcodec-63.dll,avdevice-63.dll,avfilter-12.dll,avformat-63.dll,avutil-61.dll,swresample-7.dll,swscale-10.dll} vendor/speech-windows/keo-{speech,speech-avx2,translate,translate-avx2}.exe vendor/webview2/WebView2Loader.dll
    T=x86_64_pc_windows_gnullvm P=x86_64-w64-mingw32
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=$P-clang CC_$T=$P-clang CXX_$T=$P-clang++ AR_$T=$P-ar
    # Every 64-bit PC able to run Windows 10 or 11 today has these instructions.
    enc -Ctarget-feature=+crt-static -Ctarget-cpu=x86-64-v2
    signing; npx --prefix ui tauri build --target x86_64-pc-windows-gnullvm --bundles nsis
    X="target/x86_64-pc-windows-gnullvm/release/bundle/nsis/KEO Studio_${V}_x64-setup.exe"; cp "$X" "releases/KEO-Studio-$V-Windows-Setup.exe"; cp "$X.sig" "releases/KEO-Studio-$V-Windows-Setup.exe.sig" ;;
  publish)
    python3 scripts/manifest.py
    [[ -z "$(git status --porcelain)" ]] || { echo "Commit the changes first"; exit 1 }
    cd releases; awk -v v="## $V" '$0==v{on=1;next} /^## /{on=0} on' ../CHANGELOG.md > notes.tmp
    { print "\n### Install\n\n- Mac (Apple silicon, macOS 12 or later): open the .dmg and drag KEO Studio onto Applications. The first time, choose System Settings > Privacy & Security > Open Anyway.\n- Windows 10 or 11, 64-bit: run the setup program. If Windows warns you, choose More info > Run anyway.\n\nStep by step: docs/install.md. The update.tar.gz and latest.json files are for the app's own updates.\n\n### SHA-256\n\n\`\`\`"; shasum -a 256 "KEO-Studio-$V-Mac.dmg" "KEO-Studio-$V-Windows-Setup.exe"; print "\`\`\`" } >> notes.tmp
    # A draft first, so nobody is offered an update whose files are still uploading.
    gh release create "v$V" --draft --target "$(git rev-parse HEAD)" --title "KEO Studio $V" --notes-file notes.tmp "KEO-Studio-$V-Mac.dmg" "KEO-Studio-$V-Mac-update.tar.gz" "KEO-Studio-$V-Windows-Setup.exe" latest.json KEO-Studio-Guide-Book-Mac.pdf KEO-Studio-Guide-Book-Windows.pdf
    gh release edit "v$V" --draft=false --latest; rm -f notes.tmp ;;
  *) echo "usage: scripts/release.sh previews | mac | windows | publish"; exit 1 ;;
esac
