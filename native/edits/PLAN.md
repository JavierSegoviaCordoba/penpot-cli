# The plan of the edits

The operations of `penpot-cli` in a file, without Penpot, and everything that the page of Penpot 2.20.0 does after each one: the layout, the
sizes of the texts, and the copies of the components that changed. The layout and the texts are in `native/renderer`, the values of the
tokens in `native/tokens`, and the sync of a component in `native/engine`.

States: **proven**, each commit of a recorded page of Penpot goes through it and leaves the same layers; **ported**, written and with tests of
its own, or that no recorded commit checks; **refused**, the work stops with the reason.

## Operations

| Operation | Here | In Penpot | State |
|---|---|---|---|
| `token`, another value | `src/tokens.rs` | `:set-token`, `propagate-workspace-tokens` | proven |
| `set` with `tokens` | `src/giving.rs` | `apply-token`, by kinds of values | proven |
| `board`, `rectangle`, `ellipse` and `text`, new ones | `src/drawing.rs`, `src/writing.rs`, `src/lettering.rs` | `create-shape` of the plugins, `setup-shape`, `update-attrs` | proven |
| `copy`, of a component of the file | `src/copying.rs`; `sync/instance.rs` of the engine | `instantiate-component`, `make-component-instance`, `propagate-workspace-tokens` with a scope | proven |
| `copy`, of a component of a library | the same | the same | ported |
| `layout`, of the type `flex` | `src/flexing.rs` | `create-layout-from-id` | proven |
| `move`, and the place of what is new | `src/relocating.rs` | `relocate-shapes`, `generate-relocate` | proven, and into a main or a group ported |
| `set` with `fills`, `strokes`, `shadows`, `corners`, `clip`, `constraints`, `opacity` and the letters of a text | `src/painting.rs`, `src/writing.rs` | the setters of the plugins | proven |
| `set` with `name`, `hidden`, `layout`, `width`, `height`, `x`, `y`, `parentX` and `parentY` | `src/setting.rs`, `src/arranging.rs`, `src/moving.rs` | `rename-shape-or-variant`, `update-shape-flags`, `update-layout`, `update-layout-child`, `update-dimensions`, `update-position` | proven |
| `set` in a layer of a copy | `src/marked.rs`, `src/still.rs`, `src/untied.rs` | `set-shape-attr`, `calculate-ignore-tree-wasm`, `generate-unapply-tokens` | proven |
| `remove`, which hides the layer of a copy | `src/removing.rs` | `delete-shapes`, `generate-delete-shapes`, `fix-hug-parents-sizing` | proven, and the last one ported |
| The copies of a layer that goes out of a main | `src/dangling.rs` | `propagated-copy-deletions` | proven |
| `order` with `children` | `src/ordering.rs` | `reorder-children` | proven |
| `add-variant`, with its `props` | `src/variants.rs`, `src/properties.rs`; `sync/duplicate.rs` of the engine | `add-new-variant`, `update-property-value`, `duplicate-component` | proven |

## What follows an edit

| Part | Here | In Penpot | State |
|---|---|---|---|
| The boards that are laid out again | `src/settle.rs` | `update-layout-positions` | proven |
| The texts that are measured again | `src/settle.rs`, `src/text_size.rs` | `resize-wasm-text-debounce-commit`, `apply-wasm-modifiers` | proven |
| The components that a commit changes, in their order | `src/components.rs`, `src/noted.rs` | `components-changed` | proven |
| The copies of each one | `src/following.rs` | `watch-component-changes`, `component-changed`, `sync-file` | proven |
| The commits that go together in the history | `src/history.rs` | `undo-group`, `stack-undo?` | proven |
| The guides of a board | `native/update`, and `src/giving.rs` | `move-frame-guides` | ported |

In Penpot three timers say which of these goes first, so its order is not always the same. Here it is always the same one: boards, texts,
components, and the texts whose font came late.

## Against Penpot

A real library edited in 7 ways, one of each operation and two tokens:

| Compared | Commits or files | Equal | Different |
|---|---:|---:|---:|
| The layers of the pages after each commit, in the order of Penpot | 220 | 220 | 0 |
| The same, in an invented file: `set` with each of its values | 50 | 50 | 0 |
| The same, in an invented file: `set` and `remove` in copies and in their mains | 70 | 70 | 0 |
| The same, in an invented file: new boards, texts, rectangles, ellipses and copies, a flex, and layers that go to another board | 121 | 121 | 0 |
| The whole file at the end, in the order of Penpot | 1 | 1, but for 41 ids of shadows, which Penpot makes at random | 0 |
| The whole file at the end, in the order of here | 1 | 0 | numbers up to 0.012 points away, and the lines of one text of a deleted component |

The order of Penpot is the one of its timers, so the same work twice does not leave the same numbers. The same 7 edits:

| Compared | Numbers that differ | The farthest | Ids of shadows |
|---|---:|---:|---:|
| Penpot against Penpot, the second time | 22,109 | 0.0176 points | 41 |
| Here, in its own order, against the first time | 24,940 | 0.0117 points | 41 |
| Here, in its own order, against the second time | 39,129 | 0.0176 points | 41 |

## What is refused

- Any other operation, and any other key of these ones.
- `set` with another value, `stroke-width` for the four sides at once, a board that has a grid, or a name with a path.
- A new layer in a grid, a copy, or the board of some variants; a text with a weight that no text of the page has yet.
- `move` into a grid, a copy or the board of some variants, and out of one of them or of a group.
- A colour of a library, a gradient or a picture as a colour, and the lines with arrows.
- `remove` of a main; of the last variant; out of a group, a boolean or a grid; of a board where
  a flow or an interaction goes, or that has guides.
- `order` with a place and not with all the `children`.
- `add-variant` in a board that is not a flex.

## To look at it

`record/case.mjs` writes what Penpot does to an invented file with the operations of a case of `record/cases`, without a server.

`examples/against` does the operations of a recorded run and compares the layers after each commit, in the order that Penpot had. It can write
the file too, for `oracle.js files`, and work in its own order.
