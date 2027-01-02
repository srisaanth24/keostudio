# KEO Studio

![KEO Studio, built by KEO Library](docs/pictures/banner.jpg)

*Create beyond the timeline.* A desktop video editor for Mac and Windows. Editing, captions, background removal and the other AI tools run on your own computer, without an account and without uploading your videos.

![KEO Studio](docs/pictures/effects.jpg)

## Download

| Computer | Installer | Needs |
|---|---|---|
| **Mac** | [KEO-Studio-0.17.3-Mac.dmg](https://github.com/srisaanth24/keostudiobetaprogram/releases/download/v0.17.3/KEO-Studio-0.17.3-Mac.dmg) (about 674 MB) | Apple silicon (M1 or newer), macOS 12 or later |
| **Windows** | [KEO-Studio-0.17.3-Windows-Setup.exe](https://github.com/srisaanth24/keostudiobetaprogram/releases/download/v0.17.3/KEO-Studio-0.17.3-Windows-Setup.exe) (about 674 MB) | 64-bit Windows 10 or 11 |

All versions are on the [Releases page](https://github.com/srisaanth24/keostudiobetaprogram/releases).

## Install

**Mac:** open the .dmg and drag KEO Studio onto Applications. The first time, macOS stops it: open System Settings > Privacy & Security and press **Open Anyway**.

**Windows:** run the installer. If Windows warns you, press **More info**, then **Run anyway**.

The warnings appear once, because the apps are not signed with a paid developer account. Step by step, with updating, removing and common problems: **[Installing KEO Studio](docs/install.md)**.

## Learn it

- **[Guide book](docs/guide-book.md)**: everything KEO Studio can do, in 14 short chapters. As a PDF: [Mac](docs/KEO-Studio-Guide-Book-Mac.pdf), [Windows](docs/KEO-Studio-Guide-Book-Windows.pdf). Also in the app under Help
- **[Keyboard shortcuts](docs/shortcuts.md)** for Mac and Windows
- **[What is new](CHANGELOG.md)**
- Inside the app, press **Ask KEO**. It answers in plain words, shows you the button, and does simple jobs such as "split here" or "make it 30% smaller"

## What it does

| | |
|---|---|
| **Edit** | Layers, split, trim, duplicate, markers, speed ramps, split screens, blend modes, ten ready-made masks, safe zones for 9:16, 4:5, 1:1 and 16:9 |
| **Import** | Each new video asks how you want it: only a part, trimmed, or as it is |
| **Workspace** | Every section goes anywhere: drag the timeline, player and panels to any side, let them float, or give a panel its own section. Tools are picture tiles, four in a row, and full screen shows only the video on black |
| **Text** | Plain text, headings and lists, two outlines, shadow, glow, highlight, curve, coloured words, and ready styles |
| **Objects** | Shapes, arrows, frames, icons, stickers and large emoji, plus colour, moving and blurred backgrounds |
| **Library** | 544 effects, 280 filters, 248 transitions, 210 clip animations, 173 text styles and 71 text animations with moving previews, and twenty templates |
| **Captions** | Automatic captions in Tamil, Hindi, Telugu, Malayalam, Kannada, Bengali and more, in their own or English letters |
| **Translation** | Captions into 102 languages, offline and free, with the same timing |
| **Transcript** | Read what is said and cut the video by its words |
| **Styles** | Eighty looks in five groups: Folk Art, Materials, Illustration, Darkroom and VFX. They are live filters on your own footage, and many find the person and change what is behind them |
| **Background** | Remove or blur what is behind a person, without a green screen, and put a title behind them |
| **Cameras** | Up to nine cameras lined up by their sound, and cuts between them while the video plays |
| **Sound** | A mixer with a fader, left and right and a meter for every track. Take the sound off a video, put voice and background on two tracks, reduce noise, lower music under speech, twelve voice effects |
| **Steady** | Takes the shake out of handheld video |
| **Slow motion** | Missing pictures are drawn in between, so slow video stays smooth |
| **Movement** | Keyframes by hand or automatic, tools that copy, repeat, reverse and mirror them, movement that follows the sound, 33 ready moves, twenty curves and your own, a drawing pen, motion tracking |
| **3D** | A camera with real depth and focus, 36 ready shots that join into longer ones, and 3D turns for any layer. **3D photo** cuts a person out of a picture and moves a camera past them |
| **Motion graphics** | Nineteen, such as name tags, charts, counters, countdowns, tickers and credits |
| **Colour** | Wheels for shadows, midtones and highlights, scopes, auto colour, 30 looks. **Custom** copies the light and colours of any picture or clip to your timeline |
| **Record** | Your voice or your screen, straight into the project |
| **Export** | H.264, H.265, AV1 and ProRes, where the computer supports them. Also GIF, or only the sound |
| **Another device** | Export the project itself, choose which files go along, and go on with the same edit on another Mac or Windows computer |
| **Pictures that explain** | Tools, blend modes, masks, looks, speed ramps and equaliser settings are shown as pictures instead of described in words |
| **Your way** | Reorder and resize the workspace, five greys, button and clip colours, corners, letters, usual lengths, and any keyboard shortcut |

| | |
|---|---|
| ![Motion graphics](docs/pictures/graphics.jpg) | ![3D camera](docs/pictures/space.jpg) |
| ![Cameras](docs/pictures/cameras.jpg) | ![Mixer](docs/pictures/mixer.jpg) |
| ![Custom: copy the colours of a picture](docs/pictures/custom.jpg) | ![Ask KEO](docs/pictures/ask.jpg) |

## Good to know

- **Captions** use the better speech model, which is built in. On an older computer, above all on Windows, where it runs on the processor, choose the fast one under Settings > Editing. Fast or mixed speech still needs correcting by hand.
- **The offline translator** adds itself the first time KEO Studio opens: one download of 1.35 GB from huggingface.co. It can be switched off or removed under Settings > Editing. It is good with most Indian and world languages, weaker with Sinhala and Assamese, and poor when the speech itself is Tanglish. Check the lines before you publish.
- **Audio separation** works best with one voice over quiet music or noise. It does not split a song into singing and instruments.
- **Ask KEO online**, the chat that edits for you, needs your own AI provider key, or an AI app connected through KEO MCP. Everything else works without one.
- The Windows version is built on a Mac and has had less testing. Please report problems under Issues.

## Updates

KEO Studio looks for a newer version on the Releases page when it opens (Settings > General turns that off) and shows an Update button. **Updates** and **Go back** on the opening screen look for a new version or put an older one in place. Nothing is downloaded until you choose it, and a download that is not signed with the project's own key is refused. This needs the repository to be public.

## KEO MCP

Open KEO MCP in the app, turn it on, choose your AI app and follow its steps. There are steps for Claude, Claude Code, Codex, the ChatGPT desktop app, Antigravity, Gemini CLI, Cursor, VS Code, Copilot CLI, OpenCode, LM Studio, and any other app that can start a local MCP server (stdio). For Claude Code on a Mac:

```bash
claude mcp add --scope user keo-studio -- "/Applications/KEO Studio.app/Contents/MacOS/keo-studio" --mcp
```

It talks only to the app on the same computer, is off until you turn it on, and every change to a project can be undone. Its 91 tools cover editing, media, settings, panels, versions, captions, templates and exports.
They leave out API keys, paid online services, recordings, deleting files and the permissions of KEO MCP itself.

## Small laptops

KEO Studio looks at memory, processor and graphics and picks a level: Light, Balanced or Full. You can change it in Settings.
Light uses smaller previews, less memory, small copies of large videos, and fewer decoders. Exports keep full quality.
Without a working graphics driver it draws with the processor instead.

## Build it yourself

Needs Rust, Node 22 or newer, and the files listed in [vendor](vendor/README.md). Everything is built on a Mac, the Windows installer too.

```bash
npm --prefix ui install
npx --prefix ui tauri build --bundles app      # target/release/bundle/macos/KEO Studio.app
cargo test --workspace --exclude keo-studio    # engine tests
```

For interface work in a browser, start `cargo run -p keo-studio-engine --example keo-devserver`, then `npm --prefix ui run dev`.
That server is a development tool on 127.0.0.1 and is not part of the app. Set `KEO_DATA_DIR` to keep test data apart.

How a version is released:

1. Set the version in `Cargo.toml`, `ui/package.json` and `src-tauri/tauri.conf.json`, and write what is new in `CHANGELOG.md`.
2. Run the tests above.
3. `scripts/release.sh mac` makes the .dmg, and `scripts/release.sh windows` the setup program. Both sign their update files with a key that is kept outside this project.
4. Commit and push, then `scripts/release.sh publish` puts them on the Releases page, where installed copies find the update.

## How it is made

A Rust engine does the editing, drawing and exporting. A Tauri 2 window shows a React interface that only sends requests to it.

| Crate | Work |
|---|---|
| `keo-core` | Ids, rational frame rates, errors, folders |
| `keo-timeline`, `keo-keyframes` | Timeline model and every edit command |
| `keo-effects`, `keo-transitions` | Effect, transition and clip animation catalogues with their shaders |
| `keo-render` | wgpu compositor, text, colour, scopes |
| `keo-media`, `keo-audio`, `keo-motion-tracking` | Decoding, analysis, sound, tracking |
| `keo-export` | Render queue and encoders |
| `keo-project` | Project files, autosave, recovery, versions, archives, history |
| `keo-templates`, `keo-plugin` | [Template format](docs/template-format.md), [plugins](docs/plugins.md) |
| `keo-local-ai` | On-device models: people, faces, speech, translation |
| `keo-provider`, `keo-ai` | Provider connections; planning and checked edit commands |
| `keo-studio-engine` | One open project; `dispatch` and `blob` are the whole interface used by the window |
| `src-tauri` | The window: passes requests to the engine |

## Promises the code keeps

- Source media is never changed. Edits are commands on a project file.
- An AI model can only return edit commands. They are checked, applied to a draft, and kept only if you accept.
- API keys live in the system keychain. They are never sent to the interface or written to logs and projects.
- Nothing is sent to a provider until you allow it, and the request screen lists what will be sent.
- Media is decoded and encoded by FFmpeg (LGPL build), which runs as a separate program.

## Programs and models inside

FFmpeg (LGPL), whisper.cpp, llama.cpp and Whisper (MIT), Hy-MT3 by Tencent (Apache 2.0), MediaPipe Selfie Segmentation and MODNet (Apache 2.0), and YuNet (MIT). Details are in [vendor](vendor/README.md), and every licence is in the app under Help > Rights and licences.

## Rights

KEO Studio is built by KEO Library. © 2026 KEO Library. All rights reserved. See [LICENSE](LICENSE). What you make with it is yours.
