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
| `text`, a new one, with its board, its font and its letters | `src/writing.rs`, `src/lettering.rs` | `createText`, `relocate-shapes`, `update-attrs` | proven |
| `remove` | `src/removing.rs` | `delete-shapes`, `generate-delete-shapes`, `fix-hug-parents-sizing` | proven, and the last one ported |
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
| The whole file at the end, in the order of Penpot | 1 | 1, but for 41 ids of shadows, which Penpot makes at random | 0 |
| The whole file at the end, in the order of here | 1 | 0 | numbers up to 0.012 points away, and the lines of one text of a deleted component |

## What is refused

- Any other operation, and any other key of these ones.
- `set` with something that is not `tokens`, in a layer of a copy, or with `stroke-width` for the four sides at once.
- `text` in a grid, a group, a copy, or the board of some variants; with a weight that no text of the page has yet.
- `remove` of a layer of a copy, which Penpot hides; of a main; of the last variant; out of a group, a boolean or a grid; of a board where
  a flow or an interaction goes, or that has guides.
- `order` with a place and not with all the `children`.
- `add-variant` in a board that is not a flex.
- After a step: a piece of a copy that moves in its board, or a layer that loses a token that nobody took off. The program in ClojureScript puts both back.

## To look at it

`examples/against` does the operations of a recorded run and compares the layers after each commit, in the order that Penpot had. It can write
the file too, for `oracle.js files`, and work in its own order.
