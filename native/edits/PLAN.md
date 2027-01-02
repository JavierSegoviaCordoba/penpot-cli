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
| `token`, a new one | `src/tokens.rs` | `create-token` | proven |
| `set` with `tokens` | `src/giving.rs` | `apply-token`, by kinds of values | proven |
| `board`, `rectangle`, `ellipse` and `text`, new ones | `src/drawing.rs`, `src/writing.rs`, `src/lettering.rs` | `create-shape` of the plugins, `setup-shape`, `update-attrs` | proven |
| `path`, a new one or its `d` | `src/pathing.rs`, `src/svg`; `path` of the engine | `createPath`, `parse` of svg/path/parser.js, `calc-selrect` | proven; the texts of `d` also against parser.js, 1,195 paths with the same numbers |
| `duplicate` | `src/duplicating.rs` | `duplicate-shapes`, `generate-duplicate-changes` | proven |
| `copy`, of a component of the file | `src/copying.rs`; `sync/instance.rs` of the engine | `instantiate-component`, `make-component-instance`, `propagate-workspace-tokens` with a scope | proven |
| `copy`, of a component of a library | the same | the same | ported |
| `layout`, of the type `flex` | `src/flexing.rs` | `create-layout-from-id` | proven |
| `layout`, of the type `grid`; what is new, `move` and `remove` in a grid, with `index` or with `row` and `column` | `src/gridding.rs`, `src/relocating.rs`; `grid` of the engine | `create-layout-from-id`, `move-shapes-to-frame`, `generate-relocate`, `assign-cells` | proven |
| `track` and `cell` | `src/tracking.rs`; `grid` of the engine | `add-layout-track`, `remove-layout-track`, `change-layout-track`, `reorder-layout-track`, `update-grid-cell`, `update-grid-cell-position`, `change-cells-mode` | proven |
| `move`, and the place of what is new | `src/relocating.rs` | `relocate-shapes`, `generate-relocate` | proven, and into a main or a group ported |
| `set` with `fills`, `strokes`, `shadows`, `corners`, `clip`, `constraints`, `opacity` and the letters of a text | `src/painting.rs`, `src/writing.rs` | the setters of the plugins | proven |
| `set` with `name`, `hidden`, `layout`, `width`, `height`, `x`, `y`, `parentX` and `parentY` | `src/setting.rs`, `src/arranging.rs`, `src/moving.rs` | `rename-shape-or-variant`, `update-shape-flags`, `update-layout`, `update-layout-child`, `update-dimensions`, `update-position` | proven |
| `set` in a layer of a copy | `src/marked.rs`, `src/still.rs`, `src/untied.rs` | `set-shape-attr`, `calculate-ignore-tree-wasm`, `generate-unapply-tokens` | proven |
| `set` with `text`, `lineHeight`, `letterSpacing`, `textTransform`, `textDecoration`, `direction` and `verticalAlign` | `src/writing.rs`, `src/lettering.rs` | `change-text`, `update-attrs` | proven |
| `set` with `blur`, `backgroundBlur`, `blocked`, `proportionLock`, `blendMode` and `fixedWhenScrolling` | `src/details.rs` | the setters of the plugins | proven |
| `set` with `dropTokens` | `src/details.rs` | `update-shapes` | ported |
| `remove`, which hides the layer of a copy | `src/removing.rs` | `delete-shapes`, `generate-delete-shapes`, `fix-hug-parents-sizing` | proven, and the last one ported |
| The copies of a layer that goes out of a main | `src/dangling.rs` | `propagated-copy-deletions` | proven |
| `order` with `children` | `src/ordering.rs` | `reorder-children` | proven |
| `add-variant`, with its `props` | `src/variants.rs`, `src/properties.rs`; `sync/duplicate.rs` of the engine | `add-new-variant`, `update-property-value`, `duplicate-component` | proven |
| `component`, of a board | `src/mains.rs`, `src/naming.rs` | `add-component`, `rename-component-and-main-instance` | proven |
| `to-variants` and `combine` | `src/combining.rs`, `src/joining.rs` | `transform-in-variant`, `combine-as-variants`, `generate-make-shapes-variant` | proven |
| `property` with `add`, `rename` and `value` | `src/property.rs` | `add-new-property`, `update-property-name`, `update-property-value` | proven |
| `link`, without animations | `src/linking.rs` | `add-interaction`, `add-flow` | proven |
| `plugin-data` | `src/plugin_data.rs` | `set-plugin-data` | proven |

## What follows an edit

| Part | Here | In Penpot | State |
|---|---|---|---|
| The boards that are laid out again | `src/settle.rs` | `update-layout-positions` | proven |
| The texts that are measured again | `src/settle.rs`, `src/text_size.rs` | `resize-wasm-text-debounce-commit`, `apply-wasm-modifiers` | proven |
| The components that a commit changes, in their order | `src/components.rs`, `src/noted.rs` | `components-changed` | proven |
| The copies of each one | `src/following.rs` | `watch-component-changes`, `component-changed`, `sync-file` | proven |
| The commits that go together in the history | `src/history.rs` | `undo-group`, `stack-undo?` | proven |
| The layers of a grid that go to their cells, and take the order of them | `src/gridding.rs`; `apply/grids.rs` of the engine | the last part of `generate-update-shapes` | proven |
| The guides of a board | `native/update`, and `src/giving.rs` | `move-frame-guides` | proven |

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
| The same, in an invented file: grids, their columns, rows and cells, and the layers that go in and out of them, also in a copy and its main | 135 | 135 | 0 |
| The same, in an invented file: components, tokens, links, plugin data, and a board with guides that moves | 26 | 26 | 0 |
| The same, in an invented file: components that are combined, a component with variants, and their properties | 65 | 65 | 0 |
| The same, in an invented file: layers, copies, mains and whole boards that are duplicated | 29 | 29 | 0 |
| The same, in an invented file: paths with each kind of line, also in a component and its copy | 13 | 13 | 0 |
| The same, in an invented file: other words in a text, its spaces, its blurs and its switches, also in a main with a copy | 47 | 47 | 0 |
| The same, in an invented file: booleans, one with a text and one in a component with a copy, whose layers change | 28 | 28 | 0 |
| The whole file at the end of the invented ones with components, variants, duplicates, paths and words | 5 | 5, but for the id of a blur, which Penpot makes at random | 0 |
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
- `set` with `runs`, `rotation`, `flipX` or `flipY`, and a token for the four sides of a line at once.
- `component` of several layers, or of one that is not a board; `property` that goes away; a link with an animation.
- `duplicate` of a variant, of a layer of a grid, of a board with guides, or of the main of a deleted component.
- `to-variants` and `combine` in a grid.
- A new layer in a copy, or in the board of some variants when it is not a component; a text with a weight that no text of the page has yet.
- `move` into a copy, and out of one, of the board of some variants or of a group.
- A colour of a library, a gradient or a picture as a colour, and the lines with arrows.
- `remove` of a main; of the last variant; out of a group or a boolean; of a board where
  a flow or an interaction goes, or that has guides.
- `order` with a place and not with all the `children`.
- `add-variant` in a board that is not a flex.

## To look at it

`record/case.mjs` writes what Penpot does to an invented file with the operations of a case of `record/cases`, without a server.

`examples/against` does the operations of a recorded run and compares the layers after each commit, in the order that Penpot had. It can write
the file too, for `oracle.js files`, and work in its own order.
