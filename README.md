# KEO Studio

*Create beyond the timeline.* A desktop video editor with a Rust engine, a Tauri 2 window and a React interface.
Editing, templates and the AI tools work offline on your own computer. An AI app such as Claude can use the whole app through KEO MCP.

![Installer](packaging/mac/background.png)

## Install

Download an installer from the Releases page. The Mac version is for Apple silicon, macOS 12 or later. The Windows version is for 64-bit Windows 10 and 11.
The apps are not signed by a paid developer account, so the first start needs a confirmation: on a Mac, open System Settings > Privacy & Security and choose Open Anyway; on Windows, choose More info > Run anyway.

## Updates

KEO Studio looks for a newer version on this Releases page when it opens (Settings > General turns that off) and shows an Update button. Nothing is downloaded until you choose it, and a download that is not signed with the project's own key is refused.
Versions before 0.6.0 cannot update themselves: install 0.6.0 once by hand.

## AI on your computer

Background removal and blur, motion tracking, face hiding, follow a person, auto captions, silence removal, auto colour and reframing run locally. Nothing is uploaded.

## What is in the editor

- Cut blocks between clips: click one to choose a transition, right-click to use it on every cut
- Layers, split-screen layouts, blend modes and ten ready-made masks
- 190 effects, 95 filters, 99 transitions and 112 animations, each with a moving preview. A whole family shares one picture, so they are easy to compare
- Effects on one clip or on the whole picture, and colour wheels for shadows, midtones and highlights
- Titles, automatic captions, a caption list and translation into 29 languages, all under Text
- A Keyframes panel with twenty moves, twenty curves and your own curves; keyframes can be dragged on the timeline
- Named markers in eight colours, a button for everything a clip can do, and duplicates after a clip or above it
- Safe zones for 9:16, 4:5, 1:1 and 16:9, in the player and in the export window
- A workspace you can reorder, resize and save, a small media monitor, and a guide that explains any button you point at
- A dark grey workspace; the button colour in Settings changes only buttons and choices

## KEO MCP

Open KEO MCP in the app, turn it on, and add it to your AI app. For Claude Code on a Mac:

```bash
claude mcp add --scope user keo-studio -- "/Applications/KEO Studio.app/Contents/MacOS/keo-studio" --mcp
```

It talks only to the app on the same computer, is off until you turn it on, and every change to a project can be undone. Its 82 tools cover editing, media, settings, panels, versions, captions, templates and exports.
They leave out API keys, paid online services, recordings, deleting files and the permissions of KEO MCP itself.

## Small laptops

KEO Studio looks at memory, processor and graphics and picks a level: Light, Balanced or Full. You can change it in Settings.
Light uses smaller previews, less memory, small copies of large videos, and fewer decoders. Exports keep full quality.
Without a working graphics driver it draws with the processor instead.

## Run

Needs Rust, Node 22 or newer, and the files listed in [vendor](vendor/README.md). `scripts/release.sh mac` and `scripts/release.sh windows` make the installers.

```bash
npm --prefix ui install
npx --prefix ui tauri build --bundles app      # target/release/bundle/macos/KEO Studio.app
cargo test --workspace --exclude keo-studio    # engine tests
```

For interface work in a browser, start `cargo run -p keo-studio-engine --example keo-devserver`, then `npm --prefix ui run dev`.
That server is a development tool on 127.0.0.1 and is not part of the app. Set `KEO_DATA_DIR` to keep test data apart.

## Layout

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
| `keo-local-ai` | On-device models: people, faces, speech |
| `keo-provider`, `keo-ai` | Provider connections; planning and checked edit commands |
| `keo-studio-engine` | One open project; `dispatch` and `blob` are the whole interface used by the window |
| `src-tauri` | The window: passes requests to the engine |

## Promises the code keeps

- Source media is never changed. Edits are commands on a project file.
- An AI model can only return edit commands. They are checked, applied to a draft, and kept only if you accept.
- API keys live in the system keychain. They are never sent to the interface or written to logs and projects.
- Nothing is sent to a provider until you allow it, and the request screen lists what will be sent.
- Media is decoded and encoded by FFmpeg (LGPL build), which runs as a separate program.
