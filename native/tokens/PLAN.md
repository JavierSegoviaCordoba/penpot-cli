# The plan of the tokens

What Penpot 2.20.0 does with the design tokens of a file when it takes an update: it works out the value of each token (`resolve-tokens`, with Style
Dictionary) and writes it in the layers that have it (`propagate-workspace-tokens`). Progress is counted here.

**76 functions of Penpot, without the libraries under them: 74 proven, 2 refused.**

States: **proven**, recorded answers of Penpot go through it and are the same; **refused**, the work stops with the reason.

## Against Penpot

| Cases | Equal | Different | Refused |
|---|---:|---:|---:|
| Values of invented tokens (`tests/values`) | 223 | 0 | 0 |
| Small invented files, written in their layers (`tests/layers`) | 15 | 0 | 1, a place and a turn |

`recorder/` makes both answers with the functions of Penpot in Node. `examples/replay.rs` does the same with the commits of a page process of Penpot, and
compares every layer of the file each time that it wrote the tokens.

## Where each thing is

| Part | Here | In Penpot, under `frontend/src/app/main` | State |
|---|---|---|---|
| The sets that are on, of the file or of its source | `src/library.rs` | `data/helpers.cljs` 42 to 56; `get-tokens-in-active-sets`, `common/src/app/common/files/tokens.cljc` 756 | proven |
| The 30 functions of the values | `src/resolve.rs`, `src/parse`, `src/dictionary`, `src/math`, `src/color` | `data/style_dictionary.cljs` 59 to 609 | proven |
| Which value goes where, and in which order | `src/write/collect.rs`, `src/order` | `data/workspace/tokens/propagation.cljs` 35 to 128 | proven |
| The colour of the page | `src/write/active.rs` | the same, 138 | proven |
| The whole page | `src/write/mod.rs` | the same, 167 and 234 | proven |
| Corners | `src/write/radius.rs` | `data/workspace/tokens/application.cljs` 51, 64 | proven |
| Opacity | `src/write/mod.rs` | the same, 76 | proven |
| Strokes, width and colour | `src/write/stroke.rs` | the same, 132, 181 | proven |
| Fills | `src/write/colour.rs` | the same, 161, 169, 224 | proven |
| Shadows | `src/write/shadow.rs` | the same, 194, 211 | proven |
| Gap, padding and margin | `src/write/layout.rs` | the same, 236 to 296 | proven |
| The least and the most of a size | `src/write/limits.rs` | the same, 310 | proven |
| Texts and whole text styles | `src/write/text.rs`, `src/fonts.rs` | the same, 327 to 510 | proven |
| Width and height | `src/write/size.rs`; the engine lays out what follows | the same, 526, 537, 590 | proven |
| The turn of a layer | | the same, 89 | refused |
| The place of a layer | | the same, 282 | refused |

`scoped-shapes` is out: an update never limits itself to some layers.

## What it gives back

`write::write` leaves the layers written and says which boards Penpot then lays out, which texts it measures and the colour of the page. It does not touch
`:position-data`, but for what moves with a size.

## What Penpot does wrong, and is done here too

- A token with an error takes the opacity away from its layer, and gives the font of a text an id that does not exist.
- Attributes with the same value in a layer are written together by the function of the first one. Some are lost, and a margin or a padding gets keys of others.
  The first one is the one of the first layer of the page that has the same attributes, so a layer changes what happens in another.
- A margin looks for the parent in the page that is open. In another page it is not written. This is read in the source; no recorded case goes through it.
- A weight is left in the text twice, as `:font-weight` and as `:weight`.
- A shadow gets another id each time, so its layers always change.

## What is refused

- `x`, `y` and `rotation`; an attribute that takes no token, which makes Penpot fail.
- A limit of a size in a board with a grid; a text with its colour written as in old files; a font whose name begins or ends with a sign.
- A token whose value is not worked out as Penpot does (see `src/unknown.rs`), only when a layer has it. What makes Penpot fail as a whole is refused as a whole.
