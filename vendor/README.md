# Programs and models used by KEO Studio

These are bundled with the installers. The large ones are not in Git, because GitHub limits file size. To build from source, put them here:

| File | What | Licence |
|---|---|---|
| `ffmpeg/ffmpeg`, `ffmpeg/ffprobe` | FFmpeg for the Mac, LGPL build | LGPL 2.1+ |
| `ffmpeg-windows/` | FFmpeg win64 LGPL shared build: `ffmpeg.exe`, `ffprobe.exe`, DLLs | LGPL 3 |
| `webview2/WebView2Loader.dll` | From the `webview2-com-sys` crate | Microsoft |
| `models/speech.bin` | Whisper base, quantised for whisper.cpp (about 60 MB) | MIT |
| `models/speech-better.bin` | Whisper Large v3 Turbo, quantised for whisper.cpp (574 MB) | MIT |
| `speech/keo-speech` | whisper.cpp command-line program for the Mac, using its graphics chip | MIT |
| `speech-windows/keo-speech.exe`, `keo-speech-avx2.exe` | The same for Windows: any PC, and PCs with AVX2 | MIT |
| `speech/keo-translate`, `speech-windows/keo-translate.exe`, `keo-translate-avx2.exe` | The translator, made with llama.cpp 1.2.0 | MIT |
| `models/previews.pack` | The moving previews of the library, drawn by `scripts/release.sh previews`. Without it the app draws them when they are first shown | KEO Library |
| `models/person-fast.onnx` | MediaPipe Selfie Segmentation (included) | Apache 2.0 |
| `models/person-best.onnx` | MODNet (included) | Apache 2.0 |
| `models/faces.onnx` | YuNet (included) | MIT |

The offline translator's model (Hy-MT3 1.8B by Tencent, quantised, 1.35 GB, Apache 2.0) is not here or in the installers. The app downloads it once from huggingface.co and checks its fingerprint; see `crates/keo-local-ai/src/translate.rs`. Its program is built from [tools/keo-translate](../tools/keo-translate).

Without the speech files the app still builds; auto captions then say the model is missing.
