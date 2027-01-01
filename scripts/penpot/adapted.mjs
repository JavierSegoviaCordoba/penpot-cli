// The code of this repository that does by hand what a function of Penpot does, because that one needs a browser, a store or a server. Nobody copies it
// again when Penpot changes: `npm run changes` looks at the original ones and says which of these have to be read again.
//
// `file` and `names`: ours. `from`: where the original is, and its forms; without forms, the whole file. What can be taken as it is does not go here but
// in pieces.mjs.
const workspace = 'frontend/src/app/main/data/workspace';
const renderer = 'frontend/src/app/render_wasm/api.cljs';
const src = name => `src/penpot_cli/${name}`;

export const adapted = [
  // --- the renderer without the page
  {
    file: src('engine.cljs'), names: ['put-shapes!', 'load-page!'],
    from: [[renderer, ['set-objects', 'set-objects-sync', 'set-object-host-attrs']]],
  },
  {
    file: src('engine.cljs'), names: ['apply-modifiers'],
    from: [[`${workspace}/modifiers.cljs`, ['apply-wasm-modifiers']], [`${workspace}/shapes.cljs`, ['update-shapes']]],
  },
  {
    file: src('engine.cljs'), names: ['text-modifiers'],
    from: [[`${workspace}/wasm_text.cljs`, ['resize-wasm-text-modifiers', 'get-wasm-text-new-size', 'keep-layout-fill-size']]],
  },
  {
    file: src('engine.cljs'), names: ['stale-texts'],
    from: [[renderer, ['text-size-stale?']]],
  },
  {
    file: src('engine.cljs'), names: ['faces', 'face-url', 'load-fonts!'],
    from: [['exporter/src/app/wasm/render.cljs', ['find-variant', 'make-resolve-font', 'fetch-gfont-bytes', 'fetch-builtin-font-bytes', 'scene-fallback-fonts', 'provision-fallback-fonts!']]],
  },
  {
    file: src('engine.cljs'), names: ['image-ids', 'load-images!'],
    from: [['exporter/src/app/wasm/render.cljs', ['provision-images!']]],
  },
  {
    file: src('engine.cljs'), names: ['new-renderer!', 'picture'],
    from: [['exporter/src/app/wasm.cljs', ['init!']], ['exporter/src/app/wasm/render.cljs', ['render-object-bytes', 'relayout-text!']]],
  },
  // --- the values of the tokens
  {
    file: src('values.cljs'), names: ['set-layout', 'set-layout-child'],
    from: [[`${workspace}/shape_layout.cljs`, ['update-layout', 'update-layout-child']]],
  },
  {
    file: src('values.cljs'), names: ['put-value', 'set-size'],
    from: [[`${workspace}/tokens/application.cljs`, [
      'attributes->shape-update', 'update-shape-radius-for-corners', 'update-opacity', 'update-stroke-width-side', 'update-fill', 'update-stroke-color', 'update-fill-stroke',
      'update-shadow', 'update-layout-padding', 'update-layout-item-margin', 'update-layout-gap', 'update-layout-sizing-limits', 'apply-dimensions-token',
    ]]],
  },
  {
    file: src('values.cljs'), names: ['typography', 'merge-text', 'closest'],
    from: [[`${workspace}/tokens/application.cljs`, [
      'update-typography', 'generate-text-shape-update', 'create-font-family-text-attrs', 'generate-font-family-text-shape-update', 'generate-font-weight-text-shape-update',
      'update-closest-font-variant-id-by-weight', 'update-line-height', 'update-letter-spacing', 'update-text-case', 'update-text-decoration', 'update-font-size',
    ]]],
  },
  {
    file: src('values.cljs'), names: ['installed-fonts'],
    from: [['frontend/src/app/main/data/fonts.cljs', ['fonts-fetched']]],
  },
  {
    file: src('values.cljs'), names: ['with-values', 'backgrounds'],
    from: [[`${workspace}/tokens/propagation.cljs`, ['propagate-tokens', 'update-canvas-background']]],
  },
  // --- the page without a screen
  {
    file: src('page.cljs'), names: ['open!', 'load-shapes!', 'show-page!'],
    from: [
      ['frontend/src/app/main/data/workspace.cljs', ['initialize-workspace', 'finalize-workspace', 'update-page-position-data']],
      [`${workspace}/pages.cljs`, ['initialize-page', 'finalize-page']],
      ['frontend/src/app/main/ui/workspace/viewport_wasm.cljs'],
    ],
  },
  {
    file: src('page.cljs'), names: ['settle!', 'settled', 'measure!'],
    from: [[`${workspace}/reflow.cljs`, ['reducer', 'install-pending-subscription!', 'settled']]],
  },
  {
    file: src('page.cljs'), names: ['together'],
    from: [[`${workspace}/variants.cljs`, ['variants-switch']]],
  },
  // --- what is asked of the layers
  {
    file: src('switching.cljs'), names: ['variant-with'],
    from: [[`${workspace}/variants.cljs`, ['variant-switch']]],
  },
  {
    file: src('page_ids.cljs'), names: ['with-new-ids'],
    from: [[`${workspace}/pages.cljs`, ['duplicate-page']]],
  },
  {
    file: src('copies.cljs'), names: ['resize!'],
    from: [['frontend/src/app/plugins/shape.cljs', ['shape-proxy']]],
  },
  {
    file: src('page_screen.cljs'), names: ['replace!'],
    from: [[renderer, ['request-render', 'listen-tiles-render-complete-once!', 'set-structure-modifiers', 'clean-modifiers']], [`${workspace}/thumbnails_wasm.cljs`, ['render-thumbnail']]],
  },
  {
    file: src('page_server.cljs'), names: ['replace!'],
    from: [['frontend/src/app/main/repo.cljs', ['send!', 'cmd!']]],
  },
  // --- what goes to the server
  {
    file: src('work.cljs'), names: ['send-picture!', 'with-pictures'],
    from: [[`${workspace}/media.cljs`, ['process-blobs']]],
  },
  {
    file: src('write.cljs'), names: ['body-of'],
    from: [['frontend/src/app/main/data/persistence.cljs', ['update-file-request', 'with-changes']]],
  },
  {
    file: src('design.cljs'), names: ['decoder', 'as-shape', 'as-page', 'with-objects'],
    from: [['backend/src/app/binfile/v3.clj', [
      'decode-shape', 'decode-page', 'decode-component', 'decode-color', 'decode-typography', 'read-file-shapes', 'read-file-pages', 'read-file-components', 'read-file-tokens-lib*', 'read-file-tokens-status',
    ]]],
  },
  // --- how it is compiled
  { file: 'shadow-cljs.edn', from: [['frontend/shadow-cljs.edn'], ['exporter/shadow-cljs.edn']] },
];
