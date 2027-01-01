// Shapes in the bytes that `_set_shapes_batch` and `_set_shape_text_content` read, for the invented ones of scenes.mjs.
// The layout is the one of Penpot 2.20.0 (MPL 2.0): common/src/app/common/render_wasm/api/upload.cljs and text_content.cljs.

const kinds = { frame: 0, group: 1, bool: 2, rect: 3, path: 4, text: 5, circle: 6 };
const grows = { fixed: 0, 'auto-width': 1, 'auto-height': 2 };
const sizings = { fill: 0, fix: 1, auto: 2 };
const directions = { row: 0, 'row-reverse': 1, column: 2, 'column-reverse': 3 };
const tracks = { percent: 0, flex: 1, auto: 2, fixed: 3 };
export const root = 0;

/** The layers have a number; its id has it in the last part. */
const words = id => [id ? 0xa0000000 : 0, 0, 0, id];

class Bytes {
  #parts = [];
  u8(...numbers) { this.#parts.push(Buffer.from(numbers)); return this; }
  u32(...numbers) { for (const n of numbers) { const b = Buffer.alloc(4); b.writeUInt32LE(n >>> 0); this.#parts.push(b); } return this; }
  f32(...numbers) { for (const n of numbers) { const b = Buffer.alloc(4); b.writeFloatLE(n); this.#parts.push(b); } return this; }
  id(id) { return this.u32(...words(id)); }
  add(bytes) { this.#parts.push(bytes); return this; }
  end() { return Buffer.concat(this.#parts); }
}

function give(renderer, bytes) {
  const at = renderer._alloc_bytes(bytes.length);
  renderer.HEAPU8.set(bytes, at);
}

const CHILDREN = 1, GROW = 0x40, ITEM = 0x80, FLEX = 0x100;

function shapeBytes(s) {
  const { x, y, width, height, flex, padding = [0, 0, 0, 0], margin = [0, 0, 0, 0], h = 'fix', v = 'fix' } = s, text = s.type === 'text';
  const out = new Bytes().id(s.id).id(s.parent).u8(kinds[s.type], 0, 3, 0, 0, 0, 0, 0).f32(1, s.rotation ?? 0, 1, 0, 0, 1, 0, 0, x, y, x + width, y + height, 0, 0, 0, 0);
  out.u32(CHILDREN | (text ? GROW : 0) | (flex ? FLEX : 0) | ITEM).u32(s.children?.length ?? 0);
  for (const child of s.children ?? []) out.id(child);
  if (text) out.u8(grows[s.grow], 0, 0, 0);
  if (flex) out.u8(directions[flex], s.align ?? 0, s.content ?? 6, 0, s.justify ?? 0, s.wrap ? 0 : 1, 0, 0).f32(s.gap ?? 0, s.gap ?? 0, ...padding);
  out.f32(...margin).u8(sizings[h], sizings[v], s.minimum ? 8 : 0, 0).f32(0, 0, 0, s.minimum ?? 0).u32(0);
  return out.end();
}

const MOST_FILLS = 8, FILL = 160;

function textBytes({ spans, lineHeight = 1.2, letterSpacing = 0 }) {
  const out = new Bytes().u32(spans.length).u8(0, 0, 0, 0).f32(lineHeight, letterSpacing);
  for (const { text, size, font = [0, 0, 0, 0], weight = 400 } of spans) {
    out.u8(0, 0, 0, 0).f32(size, lineHeight, letterSpacing).u32(weight, ...font, 0, 0, 0, 0, 0, Buffer.byteLength(text), 0).add(Buffer.alloc(MOST_FILLS * FILL));
  }
  return out.add(Buffer.from(spans.map(span => span.text).join(''))).end();
}

function putText(renderer, paragraphs) {
  renderer._clear_shape_text();
  renderer._set_shape_vertical_align(0);
  for (const paragraph of paragraphs) {
    give(renderer, textBytes(paragraph));
    renderer._set_shape_text_content();
  }
  renderer._update_shape_text_layout();
}

function putGrid(renderer, { columns, rows, cells, gap = 0, padding = [0, 0, 0, 0] }) {
  const trackBytes = list => list.reduce((out, [type, value]) => out.u8(tracks[type], 0, 0, 0).f32(value), new Bytes()).end();
  renderer._set_grid_layout_data(0, gap, gap, 0, 6, 0, 6, ...padding);
  give(renderer, trackBytes(rows));
  renderer._set_grid_rows();
  give(renderer, trackBytes(columns));
  renderer._set_grid_columns();
  give(renderer, cells.reduce((out, { row, column, span = 1, id = root }) => out.u32(row, 1, column, span).u8(1, 1, 0, 0).id(id), new Bytes()).end());
  renderer._set_grid_cells();
}

/** All the layers, each one after its parent, as the page of Penpot does when it opens. */
export function load(renderer, shapes) {
  renderer._init_shapes_pool(shapes.length + 100);
  for (let at = 0; at < shapes.length; at += 512) {
    const records = shapes.slice(at, at + 512).map(shapeBytes);
    give(renderer, records.reduce((out, bytes) => out.u32(bytes.length).add(bytes), new Bytes().u32(records.length)).end());
    renderer._set_shapes_batch();
  }
  for (const shape of shapes.filter(s => s.grid || s.paragraphs)) {
    renderer._use_shape(...words(shape.id));
    if (shape.grid) putGrid(renderer, shape.grid);
    if (shape.paragraphs) putText(renderer, shape.paragraphs);
  }
}

export function storeFont(renderer, font, weight, bytes) {
  give(renderer, bytes);
  renderer._store_font(...font, weight, 0, false, false);
}

/** {width, height} of a text, as `get-text-dimensions` of the page. */
export function measure(renderer, id) {
  renderer._use_shape(...words(id));
  const at = renderer._get_text_dimensions() >>> 2, [width, height] = renderer.HEAPF32.subarray(at, at + 2);
  renderer._free_bytes();
  return { width, height };
}

const same = [1, 0, 0, 1, 0, 0];

/** `changes`: {id: the six numbers of a matrix, or nothing to only lay it out again}. What moves: {id: the six numbers}. */
export function layOut(renderer, changes) {
  const out = new Bytes();
  for (const [id, matrix] of changes) out.id(id).f32(...(matrix ?? same)).u32(0);
  give(renderer, out.end());
  const at = renderer._propagate_modifiers(0) >>> 2, moved = new Map();
  for (let i = 0; i < renderer.HEAPU32[at]; i++) {
    const from = at + 1 + i * 10;
    moved.set(renderer.HEAPU32[from + 3], [...renderer.HEAPF32.subarray(from + 4, from + 10)]);
  }
  renderer._free_bytes();
  return moved;
}

/** What the page also asks for: the place of each piece of a text, the box of some layers, the path of a union, and a picture. */
export function ask(renderer, { text, layers, union, picture }) {
  const ids = list => list.reduce((out, id) => out.id(id), new Bytes()).end(), free = () => renderer._free_bytes();
  renderer._use_shape(...words(text));
  renderer._calculate_position_data();
  free();
  give(renderer, ids(layers));
  renderer._get_selection_rect();
  free();
  give(renderer, ids(union));
  renderer._calculate_bool(0);
  free();
  renderer._render_shape_raster(...words(picture), 2, 0);
  free();
}
