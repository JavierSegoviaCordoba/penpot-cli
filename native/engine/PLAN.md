# The plan of the engine

It gives the changes that Penpot 2.20.0 works out when a file takes the update of a library: what `generate-sync-file-changes` of
`app.common.logic.libraries` returns. Progress is counted here.

**254 functions, 6,095 lines of Clojure. State: 254 to do.**

States: **to do**; **ported**, written and with tests of its own; **proven**, a case of the oracle that goes through it gives the same
answer as Penpot; **refused**, the engine stops with the reason when it is needed.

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
| `position-data-close?` | 73 | 9 | to do |
| `with-own-text-size` | 82 | 18 | to do |
| `attr-equal?` | 100 | 36 | to do |
| `generate-sync-file` | 572 | 41 | to do |
| `generate-sync-library` | 613 | 42 | to do |
| `generate-sync-container` | 655 | 37 | to do |
| `uses-assets?` | 692 | 22 | to do |
| `generate-sync-shape` | 714 | 36 | to do |
| `generate-sync-text-shape` | 750 | 139 | to do |
| `generate-sync-shape-direct` | 889 | 42 | to do |
| `find-main-container` | 931 | 27 | to do |
| `geometry-sync-delta` | 958 | 7 | to do |
| `follow-parent-modifiers` | 965 | 22 | to do |
| `follow-parent-modif-tree` | 987 | 11 | to do |
| `update-geometry-untouched` | 1009 | 10 | to do |
| `generate-follow-parent` | 1019 | 16 | to do |
| `generate-sync-shape-direct-recursive` | 1035 | 174 | to do |
| `compare-children` | 1432 | 74 | to do |
| `add-shape-to-instance` | 1506 | 83 | to do |
| `remove-shape` | 1700 | 60 | to do |
| `move-shape` | 1760 | 38 | to do |
| `update-tokens` | 1873 | 39 | to do |
| `generate-update-tokens` | 1912 | 23 | to do |
| `add-update-attr-changes` | 1935 | 30 | to do |
| `text-change-value` | 1965 | 56 | to do |
| `add-update-attr-operations` | 2021 | 13 | to do |
| `reset-stale-position-data` | 2034 | 14 | to do |
| `check-detached-main` | 2048 | 11 | to do |
| `check-swapped-main` | 2059 | 17 | to do |
| `update-attrs` | 2076 | 153 | to do |
| `propagate-attrs` | 2675 | 17 | to do |
| `get-flex-child-main` | 2692 | 9 | to do |
| `update-flex-child-copy-attrs` | 2701 | 31 | to do |
| `update-grid-copy-attrs` | 2762 | 47 | to do |
| `reposition-shape` | 2835 | 45 | to do |
| `make-change` | 2880 | 6 | to do |
| `generate-sync-file-changes` | 3111 | 19 | to do |

### `files/changes_builder.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `with-objects` | 102 | 8 | to do |
| `concat-changes` | 136 | 7 | to do |
| `apply-changes-local` | 185 | 25 | to do |
| `update-shapes` | 573 | 70 | to do |

### `files/changes.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `process-changes` | 513 | 14 | to do |
| `process-operations` | 678 | 21 | to do |
| `process-operation` | 484 | 58 | to do |
| `process-change` | 483 | 532 | to do |
| `set-mask-selrect` | 773 | 38 | to do |

### `files/helpers.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `get-children-ids` | 156 | 19 | to do |
| `get-children-ids-with-self` | 175 | 4 | to do |
| `get-child` | 187 | 9 | to do |
| `get-parent-ids` | 208 | 10 | to do |
| `get-parents-with-self` | 250 | 5 | to do |
| `get-position-on-parent` | 345 | 7 | to do |
| `components-nesting-loop?` | 433 | 16 | to do |
| `append-at-the-end` | 523 | 9 | to do |

### `types/component.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `sync-attrs` | 48 | 88 | to do |
| `swap-keep-attrs` | 136 | 14 | to do |
| `resolve-sync-group` | 150 | 12 | to do |
| `get-swap-slot` | 309 | 7 | to do |
| `unhead-shape` | 361 | 9 | to do |
| `uses-library-components?` | 343 | 6 | to do |
| `set-touched-group` | 272 | 5 | to do |

### `types/container.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `get-component-shape` | 118 | 24 | to do |
| `get-head-shape` | 142 | 20 | to do |
| `get-parent-heads` | 173 | 8 | to do |
| `get-parent-copy-heads` | 181 | 8 | to do |
| `get-token-groups` | 611 | 28 | to do |
| `set-shape-attr` | 639 | 80 | to do |
| `get-direct-children` | 101 | 4 | to do |

### `types/file.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `object-containers-seq` | 230 | 6 | to do |
| `find-component-file` | 324 | 6 | to do |
| `get-component-container` | 352 | 9 | to do |
| `get-component-shape` | 379 | 23 | to do |
| `get-ref-shape` | 402 | 6 | to do |
| `find-ref-shape` | 415 | 13 | to do |
| `find-ref-component` | 469 | 17 | to do |
| `direct-copy?` | 515 | 7 | to do |
| `find-swap-slot` | 522 | 25 | to do |
| `match-swap-slot?` | 547 | 8 | to do |

### `types/shape_tree.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `add-shape` | 19 | 46 | to do |
| `delete-shape` | 79 | 26 | to do |
| `clone-shape` | 392 | 96 | to do |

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
| `hex->rgb` | 46 | 7 | to do |
| `rgb->rgba` | 53 | 9 | to do |
| `encode-mtype` | 62 | 11 | to do |
| `decode-mtype` | 73 | 10 | to do |
| `get-color-hex` | 83 | 7 | to do |
| `get-color-alpha` | 90 | 6 | to do |
| `write-solid-fill` | 96 | 8 | to do |
| `write-gradient-fill` | 104 | 37 | to do |
| `write-image-fill` | 141 | 32 | to do |
| `write-metadata` | 173 | 18 | to do |
| `read-stop` | 191 | 8 | to do |
| `read-fill` | 199 | 75 | to do |
| `from-plain` | 447 | 40 | to do |

### `types/token.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `shape-attr->token-attrs*` | 441 | 48 | to do |
| `token-attr->shape-attr` | 427 | 14 | to do |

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
| `move-vec?` | 112 | 5 | to do |
| `resize-vec?` | 117 | 5 | to do |
| `safe-size-rect` | 134 | 15 | to do |
| `mergeable-resize?` | 155 | 22 | to do |
| `merge-move` | 177 | 7 | to do |
| `merge-resize` | 184 | 14 | to do |
| `maybe-add-move` | 198 | 13 | to do |
| `maybe-add-resize` | 211 | 16 | to do |
| `move` | 270 | 16 | to do |
| `resize` | 286 | 23 | to do |
| `concat-geometry` | 346 | 29 | to do |
| `increase-order` | 375 | 5 | to do |
| `add-modifiers` | 380 | 30 | to do |
| `change-size` | 444 | 10 | to do |
| `empty?` | 516 | 7 | to do |
| `only-move?` | 542 | 10 | to do |
| `select-child` | 552 | 4 | to do |
| `transform-move!` | 591 | 8 | to do |
| `transform-resize!` | 599 | 22 | to do |
| `modifiers->transform` | 646 | 8 | to do |

### `types/path/impl.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `impl-transform-segment` | 78 | 37 | to do |
| `impl-transform` | 115 | 14 | to do |
| `read-segment` | 260 | 44 | to do |
| `from-plain` | 678 | 48 | to do |

### `types/path/segment.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `transform-content` | 1276 | 8 | to do |
| `move-content` | 1284 | 7 | to do |
| `content-close?` | 1363 | 9 | to do |

### `types/path.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `update-geometry` | 146 | 60 | to do |
| `calc-bool-content` | 558 | 7 | to do |
| `update-bool-shape` | 565 | 9 | to do |

### `types/shape/layout.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `any-layout?` | 200 | 10 | to do |
| `flex-layout?` | 186 | 7 | to do |
| `grid-layout?` | 193 | 7 | to do |
| `position-absolute?` | 538 | 7 | to do |
| `remap-grid-cells` | 1720 | 16 | to do |
| `merge-cells` | 1736 | 27 | to do |
| `check-deassigned-cells` | 1100 | 21 | to do |
| `reassign-positions` | 1150 | 34 | to do |
| `position-auto-shapes` | 1184 | 26 | to do |
| `assign-cells` | 1226 | 58 | to do |
| `add-grid-column` | 820 | 6 | to do |
| `add-grid-row` | 826 | 6 | to do |

### `geom/shapes/transforms.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `move-selrect` | 30 | 18 | to do |
| `move-points` | 48 | 7 | to do |
| `move-position-data` | 55 | 12 | to do |
| `transform-position-data` | 67 | 17 | to do |
| `move` | 84 | 22 | to do |
| `transform-points-matrix` | 188 | 50 | to do |
| `calculate-selrect` | 238 | 21 | to do |
| `calculate-transform` | 259 | 19 | to do |
| `adjust-shape-flips` | 285 | 30 | to do |
| `apply-transform-move` | 315 | 23 | to do |
| `apply-transform-generic` | 338 | 46 | to do |
| `apply-transform` | 384 | 14 | to do |
| `update-group-viewbox` | 398 | 18 | to do |
| `update-group-selrect` | 416 | 38 | to do |
| `transform-shape` | 491 | 19 | to do |
| `transform-bounds` | 524 | 10 | to do |

### `geom/shapes/common.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `points->center` | 30 | 11 | to do |
| `transform-points` | 46 | 15 | to do |
| `transform-selrect` | 61 | 18 | to do |
| `flat-points?` | 91 | 12 | to do |
| `get-points-with-area` | 108 | 14 | to do |

### `geom/shapes/constraints.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `right-vector` | 68 | 8 | to do |
| `left-vector` | 76 | 9 | to do |
| `top-vector` | 85 | 9 | to do |
| `bottom-vector` | 94 | 9 | to do |
| `center-horizontal-vector` | 103 | 15 | to do |
| `center-vertical-vector` | 118 | 14 | to do |
| `displacement` | 150 | 12 | to do |
| `side-vector` | 162 | 6 | to do |
| `side-vector-resize` | 168 | 8 | to do |
| `constraint-modifier` | 176 | 64 | to do |
| `default-constraints-h` | 250 | 8 | to do |
| `default-constraints-v` | 258 | 8 | to do |
| `normalize-modifiers` | 266 | 26 | to do |
| `calc-child-modifiers` | 292 | 71 | to do |

### `geom/shapes/points.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `width-points` | 54 | 5 | to do |
| `height-points` | 59 | 5 | to do |
| `project-t` | 77 | 17 | to do |
| `axis-aligned?` | 103 | 11 | to do |
| `parent-coords-bounds` | 114 | 47 | to do |

### `geom/shapes/intersect.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `line-line-intersect` | 375 | 22 | to do |

### `geom/shapes/text.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `grows-width?` | 16 | 7 | to do |
| `grows-height?` | 23 | 7 | to do |

### `geom/shapes.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close-attrs?` | 119 | 33 | to do |

### `geom/matrix.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close?` | 150 | 9 | to do |
| `unit?` | 159 | 9 | to do |
| `multiply!` | 168 | 31 | to do |
| `translate-matrix` | 262 | 11 | to do |
| `scale-matrix` | 283 | 11 | to do |
| `transform-in` | 375 | 9 | to do |
| `inverse` | 389 | 13 | to do |
| `move?` | 423 | 8 | to do |
| `valid-matrix?` | 85 | 4 | to do |

### `geom/point.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `length` | 234 | 7 | to do |
| `angle-with-other` | 261 | 21 | to do |
| `unit` | 396 | 8 | to do |
| `transform` | 330 | 18 | to do |

### `geom/rect.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `make-rect` | 38 | 34 | to do |
| `rect->points` | 186 | 18 | to do |
| `rect->center` | 210 | 11 | to do |
| `points->rect` | 237 | 20 | to do |
| `center->rect` | 301 | 13 | to do |
| `corners->rect` | 369 | 9 | to do |

### `geom/modifiers.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `set-objects-modifiers` | 325 | 73 | to do |
| `set-children-modifiers` | 36 | 31 | to do |
| `set-flex-layout-modifiers` | 67 | 39 | to do |
| `set-grid-layout-modifiers` | 106 | 31 | to do |
| `set-modifiers-constraints` | 137 | 16 | to do |
| `set-modifiers-layout` | 153 | 37 | to do |
| `calc-auto-modifiers` | 202 | 59 | to do |
| `find-auto-layouts` | 261 | 14 | to do |
| `full-tree?` | 275 | 7 | to do |
| `sizing-auto-modifiers` | 282 | 32 | to do |
| `filter-layouts-ids` | 314 | 11 | to do |

### `geom/bounds_map.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `objects->bounds-map` | 19 | 6 | to do |
| `transform-bounds-map` | 90 | 31 | to do |

### `geom/modif_tree.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `add-modifiers` | 13 | 16 | to do |
| `merge-modif-tree` | 29 | 9 | to do |

### `geom/shapes/tree_seq.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `resolve-tree` | 79 | 13 | to do |
| `resolve-subtree` | 92 | 12 | to do |

### `geom/shapes/min_size_layout.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `child-min-width` | 19 | 34 | to do |
| `child-min-height` | 53 | 50 | to do |

### `math.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `close?` | 204 | 7 | to do |
| `close-map?` | 211 | 13 | to do |
| `almost-zero?` | 192 | 3 | to do |
| `round-to-zero` | 195 | 7 | to do |
| `hypot` | 167 | 6 | to do |

### `data.cljc`

| Function | Line | Lines | State |
|---|---:|---:|---|
| `insert-at-index` | 654 | 11 | to do |
| `without-obj` | 404 | 5 | to do |
| `patch-object` | 360 | 33 | to do |
