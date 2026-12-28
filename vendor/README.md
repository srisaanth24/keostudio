# Programs and models used by KEO Studio

These are bundled with the installers. The large ones are not in Git, because GitHub limits file size. To build from source, put them here:

| File | What | Licence |
|---|---|---|
| `ffmpeg/ffmpeg`, `ffmpeg/ffprobe` | FFmpeg for the Mac, LGPL build | LGPL 2.1+ |
| `ffmpeg-windows/` | FFmpeg win64 LGPL shared build: `ffmpeg.exe`, `ffprobe.exe`, DLLs | LGPL 3 |
| `webview2/WebView2Loader.dll` | From the `webview2-com-sys` crate | Microsoft |
| `models/speech.bin` | Whisper base, quantised for whisper.cpp (about 60 MB) | MIT |
| `speech/keo-speech` | whisper.cpp command-line program for the Mac, using its graphics chip | MIT |
| `speech-windows/keo-speech.exe`, `keo-speech-avx2.exe` | The same for Windows: any PC, and PCs with AVX2 | MIT |
| `models/person-fast.onnx` | MediaPipe Selfie Segmentation (included) | Apache 2.0 |
| `models/person-best.onnx` | MODNet (included) | Apache 2.0 |
| `models/faces.onnx` | YuNet (included) | MIT |

The larger speech model (Whisper Large v3 Turbo, 574 MB, MIT) is not here or in the installers. The app downloads it from huggingface.co when someone asks for Better captions, and checks its fingerprint.

Without the speech files the app still builds; auto captions then say the model is missing.
