# KEO template format (version 1)

A template is one JSON file. It describes a style, not a fixed timeline: KEO Studio picks moments from the user's
footage, then builds a normal timeline that stays fully editable. Everything works offline. If an AI provider is
connected, the model may choose the shots and words instead of the local planner; the builder is the same.

The structures are defined in `crates/keo-templates/src/lib.rs`. The 20 files in `templates/` are working examples.
`Template::validate` checks a file when it is installed, tested or published.

## Details

| Field | Meaning |
|---|---|
| `format` | Always `1` |
| `id` | Lower-case letters, digits and `-` |
| `name`, `description`, `author` | Shown in the library |
| `category` | One of the 20 categories in `CATEGORIES` |
| `version`, `min_app_version` | `1.0.0` style |
| `status` | `draft`, `published` or `deprecated` |
| `width`, `height`, `fps` | Frame; `fps` is `{ "num": 24000, "den": 1001 }` |
| `seconds` | Default length |
| `ai_instructions` | Direction for the AI model: story, pace, mood |
| `previews` | Pictures added in the template editor |

## Structure

- `tracks`: `role` (`footage`, `look`, `graphics`, `titles`, `music`, `sfx`, `ambience`), `name`, `volume_db`, `ducking_db`.
- `placement`: `mode` (`highlights` picks the best moments, `full` keeps talking footage whole), `order` (`story`, `energy`),
  `fit`, `sync_to_beat`, `keep_audio`, `remove_silence`, `punch_in`.
- `sections`, in order. Each has an `id`, a `name`, a `share` of the total length, a `shot` range in seconds, a `pick`
  (`any`, `calm`, `active`, `bright`, `dark`, `faces`), `transitions` with `transition_every`, `cameras` with
  `camera_amount`, `motion_blur`, `speed` or `speed_ramp`, `effects` and `grade`.
- `look`: `grade`, `effects`, `fade_in`, `fade_out`, placed on an adjustment layer over the whole edit.

## Words, graphics and sound

- `slots`: text the user can fill in: `id`, `label`, `default`.
- `titles`: a `slot`, a `section`, an `offset` (negative counts back from the section's end), `seconds`, `x`, `y` and `text` style.
- `elements`: the same timing with a `shape`.
- `captions`: `text` style, `y` and `words` per caption.
- `audio`: `music`, `ambience` and `sfx` use built-in sound ids. `voice` treats footage sound as speech and lowers the music under it.

Positions are in 1080ths of the shorter side, measured from the centre, so a template fits any frame shape.

## Making one

Open Templates, duplicate a template, and edit it. The editor covers details, previews, AI instructions, testing on your
own media, versions, publishing and deprecating. Built-in templates cannot be changed, only duplicated.
