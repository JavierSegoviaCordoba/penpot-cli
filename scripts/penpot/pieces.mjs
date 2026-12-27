// The functions of Penpot's page that are copied as they are, by name, into namespaces of their own (vendor.mjs does it). The process that is always in
// memory needs them and does not load the page. If a new version of Penpot renames one, the build stops and says which.
//
// What cannot be copied as it is, because there it needs a browser, is in adapted.mjs.
const workspace = 'frontend/src/app/main/data/workspace';
const renderer = 'frontend/src/app/render_wasm/api.cljs';

export const pieces = [
  {
    to: 'penpot_page/modifiers.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.data.macros :as dm]
   [app.common.files.helpers :as cfh]
   [app.common.geom.matrix :as gmt]
   [app.common.geom.point :as gpt]
   [app.common.geom.rect :as grc]
   [app.common.geom.shapes :as gsh]
   [app.common.math :as mth]
   [app.common.types.component :as ctk]
   [app.common.types.container :as ctn]
   [app.common.types.modifiers :as ctm]
   [app.common.types.text :as txt]
   [app.common.uuid :as uuid]`,
    from: [
      [`${workspace}/modifiers.cljs`, ['transform-attrs', 'check-delta', 'calculate-ignore-tree', 'cached-transform', 'calculate-ignore-tree-wasm', 'parse-structure-modifiers', 'propagate-structure-modifiers', 'xf:parse-geometry-modifier', 'parse-geometry-modifiers']],
      [`${workspace}/libraries.cljs`, ['text-size-attrs', 'without-fills', 'text-size-change?', 'grow-type-after', 'sync-auto-grow-text-ids-on-page']],
    ],
  },
  {
    to: 'penpot_page/values.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.types.shape.layout :as ctl]
   [app.main.data.tinycolor :as tinycolor]`,
    from: [
      [`${workspace}/shape_layout.cljs`, ['update-shape-layout', 'fix-parent-sizing']],
      [`${workspace}/colors.cljs`, ['stroke-style-attrs', 'build-stroke-style-attrs', 'update-shape-stroke-color']],
      [`${workspace}/tokens/application.cljs`, ['value->color', 'value->shadow']],
    ],
  },
  {
    to: 'penpot_page/grid.cljs',
    requires: `
   [app.common.data :as d]
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.mem :as mem]
   [app.common.render-wasm.serializers :as sr]
   [app.common.render-wasm.wasm :as wasm]
   [app.common.uuid :as uuid]`,
    from: [[renderer, ['GRID-LAYOUT-ROW-U8-SIZE', 'GRID-LAYOUT-COLUMN-U8-SIZE', 'GRID-LAYOUT-CELL-U8-SIZE', 'set-grid-layout-data', 'set-grid-layout-rows', 'set-grid-layout-columns', 'set-grid-layout-cells', 'set-grid-layout']]],
  },
  {
    to: 'penpot_page/render.cljs',
    requires: `
   [app.common.files.helpers :as cfh]
   [app.common.render-wasm.api.select :as wselect]
   [app.common.render-wasm.helpers :as h]
   [app.common.render-wasm.mem :as mem]
   [app.common.render-wasm.mem.heap32 :as mem.h32]
   [app.common.render-wasm.serializers :as sr]
   [app.common.render-wasm.wasm :as wasm]
   [app.common.uuid :as uuid]
   [app.render-wasm.deserializers :as dr]`,
    from: [[renderer, ['initialized?', 'MODIFIER-U8-SIZE', 'MODIFIER-U32-SIZE', 'INPUT-MODIFIER-U8-SIZE', 'pixel-precision', 'pixel-precision-mode', 'propagate-modifiers', 'get-text-dimensions', 'shapes-in-tree-order']]],
  },
];
