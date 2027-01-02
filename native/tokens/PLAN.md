# The plan of the tokens

What Penpot 2.20.0 does with the design tokens of a file when it takes an update: it works out the value of each token (`resolve-tokens`, with Style
Dictionary) and writes it in the layers that have it (`propagate-workspace-tokens`). Progress is counted here.

**80 functions of Penpot, without the libraries under them: 80 proven.**

States: **proven**, recorded answers of Penpot go through it and are the same; **refused**, the work stops with the reason.

## Against Penpot

| Cases | Equal | Different | Refused |
|---|---:|---:|---:|
| Values of invented tokens (`tests/values`) | 223 | 0 | 0 |
| Tokens whose names have a part that the libraries take as theirs (`tests/names`) | 997 | 0 | 0 |
| The numbers of invented expressions (`tests/expressions`) | 669 | 0 | 0 |
| Small invented files, written in their layers (`tests/layers`) | 21 | 0 | 0 |
| Changes of the tokens of a library (`tests/changes.rs`) | 11 | 0 | 0 |

`recorder/` makes both answers with the functions of Penpot in Node. `examples/replay.rs` does the same with the commits of a page process of Penpot, and
compares every layer of the file each time that it wrote the tokens.

## Where each thing is

| Part | Here | In Penpot, under `frontend/src/app/main` | State |
|---|---|---|---|
| The sets that are on, of the file or of its source | `src/library.rs` | `data/helpers.cljs` 42 to 56; `get-tokens-in-active-sets`, `common/src/app/common/files/tokens.cljc` 756 | proven |
| The 30 functions of the values | `src/resolve.rs`, `src/names.rs`, `src/parse`, `src/dictionary`, `src/math`, `src/color` | `data/style_dictionary.cljs` 59 to 609 | proven |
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
| The turn of a layer | `src/write/turn.rs`; the engine turns what is inside | the same, 89; `data/workspace/modifiers.cljs` 1011 | proven |
| The place of a layer | `src/write/place.rs` | the same, 282; `data/workspace/transforms.cljs` 1256, 1265 | proven |
| The guides of a board that moves | `src/write/guides.rs` | `data/workspace/guides.cljs` 111 | proven |
| A token that changes, is renamed, added or deleted | `src/set_token.rs` | `:set-token`, `common/src/app/common/files/changes.cljc` 1084 | proven |

`scoped-shapes` is `write_in` in `write/mod.rs`, for a new copy of a component: proven in `native/edits` with the case `making`. It does not
look at the guides, and an update never limits itself to some layers.

## What it gives back

`write::write` leaves the layers written and says which boards Penpot then lays out, which texts it measures, the colour of the page and the new places of its guides. It does not touch
`:position-data`, but for what moves with a size.

## What Penpot does wrong, and is done here too

- A token with an error takes the opacity away from its layer, and gives the font of a text an id that does not exist.
- Attributes with the same value in a layer are written together by the function of the first one. Some are lost, and a margin or a padding gets keys of others.
  The first one is the one of the first layer of the page that has the same attributes, so a layer changes what happens in another.
- A margin looks for the parent in the page that is open. In another page it is not written (case `pages`).
- A layer inside of another one that also takes its place from a token is moved twice.
- The guides of a board go with it only in the page that is open.
- The signs `/`, `[` and `]` around the name of a font are taken off, as the quotes are.
- A token that takes the name of a later one in its set is lost, and the later one takes its place.
- A weight is left in the text twice, as `:font-weight` and as `:weight`.
- A token with a part of its name called as something that every object of JavaScript has (`a.toString`) is lost. With a part called `value` that is not the
  first one all its group is, and with `$value` or `$type` all the tokens are.
- A shadow gets another id each time, so its layers always change.

## What is refused

- An attribute that takes no token, which makes Penpot fail.
- A limit of a size in a board with a grid. A text with an old colour and fills in the binary form, which Penpot does not write.
- A token whose value is not worked out as Penpot does (see `src/unknown.rs`), only when a layer has it. What makes Penpot fail as a whole is refused as a whole.
- In an expression: a random number, the text of a function, the functions and the objects of JavaScript (`[1].at`, `constructor 5`), half of a character,
  the sine of more than half a million quarters of a turn, and what takes more than a million steps or 200 functions inside of others.
- A name that Penpot does not let a token have. One with `__proto__`, tokens that begin with `value` and others with `type`, and one that is
  put below another and takes a key of it (`a` and then `a.type`).
- A token that refers to a group with something called `value`, which gets an object of JavaScript.
- A key that is not a word and a kind of value that JSON does not have, which only a damaged file has.

The power of two numbers is the one of the system, here and in the browser: its last bit is not always the same (7 of 20,000).
