# Plugins

A plugin is a folder with a `plugin.json` and WGSL shaders. It can add effects and transitions. It has no native code,
so it can only change pixels: it cannot read files, use the network or run programs. Shaders are compiled when the plugin
is installed, and one that fails is refused. `plugins/crt-monitor` is a complete example.

`plugin.json`: `id`, `name`, `version`, `author`, `description`, `min_app_version`, and

- `effects`: `id`, `name`, `category`, `description`, `shaders` (one file per pass) and `params` (`id`, `name`, `min`, `max`, `default`).
- `transitions`: `id`, `name`, `category`, `directional`, `shader`.

Effect shaders define `fn fx(uv: vec2f) -> vec4f`. Use `tex(uv)` to read the picture, `P(n)` for parameter *n*,
`u.res` for the frame size and `unit()` for the size of one 1080p pixel.

Transition shaders define `fn tr(uv: vec2f, p: f32) -> vec4f`. `A(uv)` and `B(uv)` read the outgoing and incoming
pictures; `p` runs from 0 to 1.
