# The plan of the engine

It gives the changes that Penpot 2.20.0 works out when a file takes the update of a library: what `generate-sync-file-changes` of
`app.common.logic.libraries` returns. Progress is counted here.

**270 functions, 6,523 lines of Clojure. State: 256 proven, 12 ported, 2 refused, 0 to do.**

The flex layout and the one of the grids (`src/flex`) give the same as Penpot with the random boards of `native/random`, one inside of another,
with layers without a place and boards without layers.

States: **to do**; **ported**, written and with tests of its own; **proven**, a case of the oracle that goes through it gives the same
answer as Penpot, or the random questions of `native/random` do; **refused**, the engine stops with the reason when it is needed; **later**, it will be written, and until then it is refused.

## Against Penpot

| Cases | Equal | Different | Refused |
|---|---:|---:|---:|
| Small ones, invented | 104 | 0 | 0 |
| A real library that takes its own update | 1 | 0 | 0 |
| Real files that take the update of that library | 14 | 0 | 0 |
| The syncs of one component that a page asked for while a library was edited in 7 ways | 2,524 | 0 | 0 |
| A file that takes the update of that edited library | 1 | 0 | 0 |

Penpot has two ways to work out the lines of a boolean, and they do not give the same ones: its renderer, in the page, and its own
functions, anywhere else. `src/boolean` is the second one, which is the one of the small cases. Who uses the engine says which one with
`boolean::outline_with`, and until then a boolean is refused.

## What it depends on

| Layer | Needs |
|---|---|
| Transit, numbers, order of maps | nothing |
| Fills and paths, kept as the bytes that Penpot keeps | transit |
| Geometry: point, matrix, rect, modifiers, constraints | numbers |
| Shapes, pages, components, parents | transit |
| Applying changes (`process-change`) | shapes, geometry |
| The sync: components, colours, typographies | all of the above |
| Flex and grid layout, only for a swapped piece whose parent changes | the sync |

## What makes it equal, and not only similar

- The sync of each page, and each of its three kinds (components, colours, typographies), starts from the file as it was before, with no
  changes. So they are independent in Penpot too, and can be done at the same time.
- The order of the changes is the order of the maps of ClojureScript: the order of insertion up to 8 entries, and the order of the hash
  (Murmur3) above it. The engine has the same hash and the same order.
- Numbers are doubles, with the operations in the same order as the source. Paths are 32 bit floats, as in Penpot.
- A group of changes that is added without being applied is applied later, as there: some functions read the file as it was before.

## What is out

- The other half of an update, in the page: measuring texts, laying out, and the steps of `updating.cljs` after the sync. They still need
  the file and its libraries open in Node.
- Resetting a copy, updating a main from a copy, swapping: another entry point of Penpot, which the sync does not call.
- `variants.cljc` and `variant_properties.cljc`: the sync does not call them.
- The checks of the schema of Penpot: who applies the changes does them.

## Functions

The line is the one of the source of Penpot 2.20.0, under `common/src/app/common`.

### `logic/libraries.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `position-data-close?` | 73 | 9 | proven |
| `with-own-text-size` | 82 | 18 | proven |
| `attr-equal?` | 100 | 36 | proven |
| `generate-sync-file` | 572 | 41 | proven |
| `generate-sync-library` | 613 | 42 | proven |
| `generate-sync-container` | 655 | 37 | proven |
| `uses-assets?` | 692 | 22 | proven |
| `generate-sync-shape` | 714 | 36 | proven |
| `generate-sync-text-shape` | 750 | 139 | proven |
| `generate-sync-shape-direct` | 889 | 42 | proven |
| `find-main-container` | 931 | 27 | proven |
| `geometry-sync-delta` | 958 | 7 | proven |
| `follow-parent-modifiers` | 965 | 22 | proven |
| `follow-parent-modif-tree` | 987 | 11 | proven |
| `update-geometry-untouched` | 1009 | 10 | proven |
| `generate-follow-parent` | 1019 | 16 | proven |
| `generate-sync-shape-direct-recursive` | 1035 | 174 | proven |
| `compare-children` | 1432 | 74 | proven |
| `add-shape-to-instance` | 1506 | 83 | proven |
| `remove-shape` | 1700 | 60 | proven |
| `move-shape` | 1760 | 38 | proven |
| `update-tokens` | 1873 | 39 | proven |
| `generate-update-tokens` | 1912 | 23 | proven |
| `add-update-attr-changes` | 1935 | 30 | proven |
| `text-change-value` | 1965 | 56 | proven |
| `add-update-attr-operations` | 2021 | 13 | proven |
| `reset-stale-position-data` | 2034 | 14 | proven |
| `check-detached-main` | 2048 | 11 | proven |
| `check-swapped-main` | 2059 | 17 | proven |
| `update-attrs` | 2076 | 153 | proven |
| `propagate-attrs` | 2675 | 17 | proven |
| `get-flex-child-main` | 2692 | 9 | proven |
| `update-flex-child-copy-attrs` | 2701 | 31 | proven |
| `update-grid-copy-attrs` | 2762 | 47 | proven |
| `reposition-shape` | 2835 | 45 | proven |
| `make-change` | 2880 | 6 | proven |
| `generate-sync-file-changes` | 3111 | 19 | proven |

### `files/changes_builder.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `with-objects` | 102 | 8 | proven |
| `concat-changes` | 136 | 7 | proven |
| `apply-changes-local` | 185 | 25 | proven |
| `update-shapes` | 573 | 70 | proven |

### `files/changes.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `process-changes` | 513 | 14 | proven |
| `process-operations` | 678 | 21 | proven |
| `process-operation` | 484 | 58 | proven |
| `process-change` | 483 | 532 | proven |
| `set-mask-selrect` | 773 | 38 | proven |

### `files/helpers.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `get-children-ids` | 156 | 19 | proven |
| `get-children-ids-with-self` | 175 | 4 | proven |
| `get-child` | 187 | 9 | proven |
| `get-parent-ids` | 208 | 10 | proven |
| `get-parents-with-self` | 250 | 5 | proven |
| `get-position-on-parent` | 345 | 7 | proven |
| `components-nesting-loop?` | 433 | 16 | proven |
| `append-at-the-end` | 523 | 9 | proven |

### `types/component.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `sync-attrs` | 48 | 88 | proven |
| `swap-keep-attrs` | 136 | 14 | proven |
| `resolve-sync-group` | 150 | 12 | proven |
| `get-swap-slot` | 309 | 7 | proven |
| `unhead-shape` | 361 | 9 | proven |
| `uses-library-components?` | 343 | 6 | proven |
| `set-touched-group` | 272 | 5 | proven |

### `types/container.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `get-component-shape` | 118 | 24 | proven |
| `get-head-shape` | 142 | 20 | ported |
| `get-parent-heads` | 173 | 8 | proven |
| `get-parent-copy-heads` | 181 | 8 | proven |
| `get-token-groups` | 611 | 28 | refused |
| `set-shape-attr` | 639 | 80 | proven |
| `get-direct-children` | 101 | 4 | proven |

### `types/file.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `object-containers-seq` | 230 | 6 | proven |
| `find-component-file` | 324 | 6 | proven |
| `get-component-container` | 352 | 9 | proven |
| `get-component-shape` | 379 | 23 | proven |
| `get-ref-shape` | 402 | 6 | proven |
| `find-ref-shape` | 415 | 13 | proven |
| `find-ref-component` | 469 | 17 | proven |
| `direct-copy?` | 515 | 7 | proven |
| `find-swap-slot` | 522 | 25 | proven |
| `match-swap-slot?` | 547 | 8 | proven |

### `types/shape_tree.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `add-shape` | 19 | 46 | proven |
| `delete-shape` | 79 | 26 | proven |
| `clone-shape` | 392 | 96 | proven |

### `types/shape.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `process-shape-colors` | 1100 | 54 | proven |
| `get-all-colors` | 1160 | 15 | proven |
| `uses-library-colors?` | 1183 | 8 | proven |
| `set-fill-color` | 1009 | 11 | proven |
| `detach-fill-color` | 1028 | 5 | proven |
| `set-stroke-color` | 1033 | 11 | proven |
| `detach-stroke-color` | 1052 | 4 | proven |
| `set-shadow-color` | 1056 | 10 | proven |
| `detach-shadow-color` | 1074 | 4 | proven |
| `set-grid-color` | 1078 | 10 | proven |
| `detach-grid-color` | 1096 | 4 | proven |

### `types/library.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `sync-colors` | 69 | 20 | proven |

### `types/typography.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `uses-library-typographies?` | 63 | 12 | proven |

### `types/color.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `stroke->color` | 371 | 10 | proven |
| `shadow->color` | 381 | 5 | proven |
| `grid->color` | 386 | 14 | proven |

### `types/fills.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `fill->color` | 156 | 10 | proven |

### `types/fills/impl.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `hex->rgb` | 46 | 7 | ported |
| `rgb->rgba` | 53 | 9 | ported |
| `encode-mtype` | 62 | 11 | ported |
| `decode-mtype` | 73 | 10 | ported |
| `get-color-hex` | 83 | 7 | ported |
| `get-color-alpha` | 90 | 6 | ported |
| `write-solid-fill` | 96 | 8 | ported |
| `write-gradient-fill` | 104 | 37 | ported |
| `write-image-fill` | 141 | 32 | ported |
| `write-metadata` | 173 | 18 | ported |
| `read-stop` | 191 | 8 | proven |
| `read-fill` | 199 | 75 | proven |
| `from-plain` | 447 | 40 | ported |

### `types/token.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `shape-attr->token-attrs*` | 441 | 48 | proven |
| `token-attr->shape-attr` | 427 | 14 | proven |

### `types/text.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `node-seq` | 188 | 7 | proven |
| `transform-nodes` | 226 | 11 | proven |
| `compare-text-attr` | 248 | 33 | proven |
| `compare-text-content` | 281 | 57 | proven |
| `equal-attrs?` | 338 | 14 | proven |
| `get-first-paragraph-text-attrs` | 352 | 8 | proven |
| `get-diff-type` | 360 | 12 | proven |
| `copy-text-keys` | 422 | 16 | proven |
| `copy-attrs-keys` | 438 | 11 | proven |

### `types/modifiers.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `move-vec?` | 112 | 5 | proven |
| `resize-vec?` | 117 | 5 | proven |
| `safe-size-rect` | 134 | 15 | proven |
| `mergeable-resize?` | 155 | 22 | proven |
| `merge-move` | 177 | 7 | proven |
| `merge-resize` | 184 | 14 | proven |
| `maybe-add-move` | 198 | 13 | proven |
| `maybe-add-resize` | 211 | 16 | proven |
| `move` | 270 | 16 | proven |
| `resize` | 286 | 23 | proven |
| `concat-geometry` | 346 | 29 | proven |
| `increase-order` | 375 | 5 | proven |
| `add-modifiers` | 380 | 30 | proven |
| `change-size` | 444 | 10 | proven |
| `empty?` | 516 | 7 | proven |
| `only-move?` | 542 | 10 | proven |
| `select-child` | 552 | 4 | proven |
| `transform-move!` | 591 | 8 | proven |
| `transform-resize!` | 599 | 22 | proven |
| `modifiers->transform` | 646 | 8 | proven |

### `types/path/impl.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `impl-transform-segment` | 78 | 37 | proven |
| `impl-transform` | 115 | 14 | proven |
| `read-segment` | 260 | 44 | proven |
| `from-plain` | 678 | 48 | refused |

### `types/path/segment.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `transform-content` | 1276 | 8 | proven |
| `move-content` | 1284 | 7 | proven |
| `content-close?` | 1363 | 9 | proven |

### `types/path.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `update-geometry` | 146 | 60 | proven |
| `calc-bool-content` | 558 | 7 | proven |
| `update-bool-shape` | 565 | 9 | proven |

### `types/shape/layout.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `any-layout?` | 200 | 10 | proven |
| `flex-layout?` | 186 | 7 | proven |
| `grid-layout?` | 193 | 7 | proven |
| `position-absolute?` | 538 | 7 | proven |
| `remap-grid-cells` | 1720 | 16 | proven |
| `merge-cells` | 1736 | 27 | proven |
| `check-deassigned-cells` | 1100 | 21 | proven |
| `reassign-positions` | 1150 | 34 | proven |
| `position-auto-shapes` | 1184 | 26 | proven |
| `assign-cells` | 1226 | 58 | proven |
| `add-grid-column` | 820 | 6 | proven |
| `add-grid-row` | 826 | 6 | proven |
| `assign-cell-positions` | 1210 | 7 | proven |
| `add-grid-track` | 764 | 56 | proven |
| `remove-grid-column` | 964 | 19 | proven |
| `remove-grid-row` | 983 | 18 | proven |
| `remove-cell-areas` | 687 | 44 | proven |
| `remove-cell-areas-after` | 731 | 31 | proven |
| `reorder-grid-tracks` | 1001 | 16 | proven |
| `swap-track-content` | 1017 | 20 | proven |
| `reorder-grid-track` | 1037 | 22 | proven |
| `free-cell-push` | 1284 | 32 | proven |
| `free-cell-shapes` | 1335 | 15 | proven |
| `push-into-cell` | 1350 | 28 | proven |
| `create-cells` | 1378 | 14 | proven |
| `resize-cell-area` | 1392 | 82 | proven |
| `get-cell-by-index` | 1523 | 6 | proven |
| `reorder-grid-children` | 1550 | 18 | proven |

### `geom/shapes/transforms.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `move-selrect` | 30 | 18 | proven |
| `move-points` | 48 | 7 | proven |
| `move-position-data` | 55 | 12 | proven |
| `transform-position-data` | 67 | 17 | proven |
| `move` | 84 | 22 | proven |
| `transform-points-matrix` | 188 | 50 | proven |
| `calculate-selrect` | 238 | 21 | proven |
| `calculate-transform` | 259 | 19 | proven |
| `adjust-shape-flips` | 285 | 30 | proven |
| `apply-transform-move` | 315 | 23 | proven |
| `apply-transform-generic` | 338 | 46 | proven |
| `apply-transform` | 384 | 14 | proven |
| `update-group-viewbox` | 398 | 18 | proven |
| `update-group-selrect` | 416 | 38 | proven |
| `transform-shape` | 491 | 19 | proven |
| `transform-bounds` | 524 | 10 | proven |

### `geom/shapes/common.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `points->center` | 30 | 11 | proven |
| `transform-points` | 46 | 15 | proven |
| `transform-selrect` | 61 | 18 | proven |
| `flat-points?` | 91 | 12 | proven |
| `get-points-with-area` | 108 | 14 | proven |

### `geom/shapes/constraints.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `right-vector` | 68 | 8 | proven |
| `left-vector` | 76 | 9 | proven |
| `top-vector` | 85 | 9 | proven |
| `bottom-vector` | 94 | 9 | proven |
| `center-horizontal-vector` | 103 | 15 | proven |
| `center-vertical-vector` | 118 | 14 | proven |
| `displacement` | 150 | 12 | proven |
| `side-vector` | 162 | 6 | proven |
| `side-vector-resize` | 168 | 8 | proven |
| `constraint-modifier` | 176 | 64 | proven |
| `default-constraints-h` | 250 | 8 | proven |
| `default-constraints-v` | 258 | 8 | proven |
| `normalize-modifiers` | 266 | 26 | proven |
| `calc-child-modifiers` | 292 | 71 | proven |

### `geom/shapes/points.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `width-points` | 54 | 5 | proven |
| `height-points` | 59 | 5 | proven |
| `project-t` | 77 | 17 | proven |
| `axis-aligned?` | 103 | 11 | proven |
| `parent-coords-bounds` | 114 | 47 | proven |

### `geom/shapes/intersect.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `line-line-intersect` | 375 | 22 | proven |

### `geom/shapes/text.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `grows-width?` | 16 | 7 | proven |
| `grows-height?` | 23 | 7 | proven |

### `geom/shapes.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close-attrs?` | 119 | 33 | proven |

### `geom/matrix.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close?` | 150 | 9 | proven |
| `unit?` | 159 | 9 | proven |
| `multiply!` | 168 | 31 | proven |
| `translate-matrix` | 262 | 11 | proven |
| `scale-matrix` | 283 | 11 | proven |
| `transform-in` | 375 | 9 | proven |
| `inverse` | 389 | 13 | proven |
| `move?` | 423 | 8 | proven |
| `valid-matrix?` | 85 | 4 | proven |

### `geom/point.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `length` | 234 | 7 | proven |
| `angle-with-other` | 261 | 21 | proven |
| `unit` | 396 | 8 | proven |
| `transform` | 330 | 18 | proven |

### `geom/rect.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `make-rect` | 38 | 34 | proven |
| `rect->points` | 186 | 18 | proven |
| `rect->center` | 210 | 11 | proven |
| `points->rect` | 237 | 20 | proven |
| `center->rect` | 301 | 13 | proven |
| `corners->rect` | 369 | 9 | proven |

### `geom/modifiers.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `set-objects-modifiers` | 325 | 73 | proven |
| `set-children-modifiers` | 36 | 31 | proven |
| `set-flex-layout-modifiers` | 67 | 39 | proven |
| `set-grid-layout-modifiers` | 106 | 31 | proven |
| `set-modifiers-constraints` | 137 | 16 | proven |
| `set-modifiers-layout` | 153 | 37 | proven |
| `calc-auto-modifiers` | 202 | 59 | proven |
| `find-auto-layouts` | 261 | 14 | proven |
| `full-tree?` | 275 | 7 | proven |
| `sizing-auto-modifiers` | 282 | 32 | proven |
| `filter-layouts-ids` | 314 | 11 | proven |

### `geom/bounds_map.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `objects->bounds-map` | 19 | 6 | proven |
| `transform-bounds-map` | 90 | 31 | proven |

### `geom/modif_tree.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `add-modifiers` | 13 | 16 | proven |
| `merge-modif-tree` | 29 | 9 | proven |

### `geom/shapes/tree_seq.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `resolve-tree` | 79 | 13 | proven |
| `resolve-subtree` | 92 | 12 | proven |

### `geom/shapes/min_size_layout.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `child-min-width` | 19 | 34 | proven |
| `child-min-height` | 53 | 50 | proven |

### `math.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close?` | 204 | 7 | proven |
| `close-map?` | 211 | 13 | proven |
| `almost-zero?` | 192 | 3 | proven |
| `round-to-zero` | 195 | 7 | proven |
| `hypot` | 167 | 6 | proven |

### `data.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `insert-at-index` | 654 | 11 | proven |
| `without-obj` | 404 | 5 | proven |
| `patch-object` | 360 | 33 | proven |
