// Writes a folder that `penpot-cli check --design` reads, with an invented file: the real program then loads it, measures it and lays it out with
// the code of Penpot, and the recorder writes down what it does.
//
//   node node/design.mjs <a file of test/fixtures/design, for its head> <new folder> [<boards>] [no-booleans]
//
// Without booleans the whole check can be compared: out of the page, Penpot works out their lines with another code than its renderer.
import fs from 'node:fs';
import path from 'node:path';

const [from, to, boards = '12', booleans] = process.argv.slice(2);
const file = JSON.parse(fs.readFileSync(from, 'utf8'));
const page = Object.values(file.data.pagesIndex)[0], ROOT = '00000000-0000-0000-0000-000000000000';
const unit = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
let last = 0x1000;
const objects = {}, root = Object.values(page.objects).find(s => s.id === ROOT);
objects[ROOT] = { ...root, shapes: [] };

/** A layer inside `parent`, turned `rotation` degrees around its centre. */
function add(parent, type, x, y, width, height, more = {}) {
  const id = `00000000-0000-8000-8000-${(last++).toString(16).padStart(12, '0')}`, { rotation = 0 } = more, up = objects[parent];
  const [cos, sin] = [Math.cos(rotation * Math.PI / 180), Math.sin(rotation * Math.PI / 180)], [cx, cy] = [x + width / 2, y + height / 2];
  const turn = (px, py) => rotation ? { x: cx + (px - cx) * cos - (py - cy) * sin, y: cy + (px - cx) * sin + (py - cy) * cos } : { x: px, y: py };
  objects[id] = {
    id, type, name: `${type}-${last}`, x, y, width, height, rotation: 0, selrect: { x, y, width, height, x1: x, y1: y, x2: x + width, y2: y + height },
    points: [turn(x, y), turn(x + width, y), turn(x + width, y + height), turn(x, y + height)],
    transform: { ...unit, a: cos, b: sin, c: -sin, d: cos }, transformInverse: { ...unit, a: cos, b: -sin, c: sin, d: cos },
    parentId: parent, frameId: up.type === 'frame' ? parent : up.frameId, flipX: null, flipY: null, proportionLock: false, proportion: 1,
    r1: 0, r2: 0, r3: 0, r4: 0, strokes: [], fills: type === 'group' ? [] : [{ fillColor: '#3366AA', fillOpacity: 1 }],
    ...(['frame', 'group'].includes(type) && { shapes: [] }), ...(type === 'frame' && { hideFillOnExport: false }), ...more,
  };
  up.shapes.unshift(id);
  return id;
}

const faces = [['sourcesanspro', 'sourcesanspro', '400', 'regular'], ['gfont-work-sans', 'Work Sans', '500', '500'], ['gfont-work-sans', 'Work Sans', '700', '700']];
function text(parent, x, y, width, words, size, [fontId, fontFamily, fontWeight, fontVariantId] = faces[0], more = {}) {
  const look = {
    fontId, fontFamily, fontWeight, fontVariantId, fontSize: String(size), fontStyle: 'normal', lineHeight: '1.2', letterSpacing: '0', textAlign: 'left',
    textDirection: 'ltr', textDecoration: 'none', textTransform: 'none', typographyRefId: null, typographyRefFile: null, fills: [{ fillColor: '#111111', fillOpacity: 1 }], ...more.look,
  };
  const { look: _, ...rest } = more, content = { type: 'root', verticalAlign: 'top', children: [{ type: 'paragraph-set', children: words.split('\n').map(line => ({ type: 'paragraph', ...look, children: [{ ...look, text: line }] })) }] };
  return add(parent, 'text', x, y, width, 20, { growType: 'auto-height', content, ...rest });
}

const phrases = ['Hello John Doe', 'The seats are not kept until the office says so, and the price may change', 'Año, niño, «cita» y 1.234,50 €\nA second line, with fi fl AV To', 'A trip 🚌 with friends 🎉 and sun', 'Привет мир и добро пожаловать', 'office@example.com\n\nhttps://example.com/a-very-long-address-that-does-not-fit-in-one-line'];
const flex = (dir, gap, more) => ({ layout: 'flex', layoutFlexDir: dir, layoutGapType: 'multiple', layoutGap: { rowGap: gap, columnGap: gap }, layoutAlignItems: 'center', layoutAlignContent: 'stretch', layoutJustifyItems: 'start', layoutJustifyContent: 'start', layoutWrapType: 'nowrap', layoutPaddingType: 'simple', layoutPadding: { p1: 12, p2: 10, p3: 12, p4: 10 }, ...more });
const sizing = (h, v, more) => ({ layoutItemHSizing: h, layoutItemVSizing: v, ...more });

function grid(parent, x, y) {
  const cells = {}, tracks = { layoutGridColumns: [{ type: 'flex', value: 1 }, { type: 'flex', value: 2 }, { type: 'fixed', value: 70 }], layoutGridRows: [{ type: 'auto' }, { type: 'percent', value: 25 }, { type: 'fixed', value: 40 }] };
  const id = add(parent, 'frame', x, y, 420, 260, { layout: 'grid', layoutGridDir: 'row', layoutGap: { rowGap: 6, columnGap: 9 }, layoutAlignItems: 'start', layoutAlignContent: 'stretch', layoutJustifyItems: 'start', layoutJustifyContent: 'stretch', layoutPadding: { p1: 8, p2: 8, p3: 8, p4: 8 }, ...tracks, layoutGridCells: cells, ...(objects[parent].layout && sizing('fix', 'fix')) });
  for (let row = 1; row <= 3; row++) for (let column = 1; column <= 3; column++) {
    const empty = row === 3 && column === 2;
    const child = empty ? null : (row + column) % 2 ? text(id, x, y, 80, phrases[(row * 3 + column) % 6], 12 + column, faces[row % 3], sizing('fill', 'auto')) : add(id, 'rect', x, y, 20 + row, 18, sizing(column === 1 ? 'fill' : 'fix', 'fix'));
    const cell = `00000000-0000-8000-8000-${(last++).toString(16).padStart(12, '0')}`;
    cells[cell] = { id: cell, row, rowSpan: 1, column, columnSpan: 1, position: 'auto', alignSelf: column === 2 ? 'center' : 'auto', justifySelf: 'auto', shapes: child ? [child] : [] };
  }
}

/** A circle and a triangle cut out of a rectangle: its box comes from their lines, that a layout makes wider. */
function boolean(parent, x, y, more) {
  const lines = (x, y) => `M${x},${y}L${x + 30},${y + 10}L${x + 5},${y + 28}Z`, id = add(parent, 'bool', x, y, 60, 40, { boolType: 'difference', content: lines(x, y), shapes: [], ...more });
  add(id, 'rect', x, y, 60, 40, { r1: 6, r2: 6, r3: 0, r4: 0 });
  add(id, 'circle', x + 40, y + 20, 20, 20);
  add(id, 'path', x, y, 30, 28, { content: lines(x, y), r1: undefined, r2: undefined, r3: undefined, r4: undefined });
}

for (let i = 0; i < Number(boards); i++) {
  const x = (i % 10) * 1200, y = Math.floor(i / 10) * 1400, board = add(ROOT, 'frame', x, y, 360 + i * 7.3, 800, flex('column', 8 + i % 3, { layoutItemVSizing: i % 2 ? 'auto' : 'fix', layoutItemHSizing: 'fix' }));
  for (let j = 0; j < 6; j++) {
    const row = add(board, 'frame', x, y + j * 60, 300, 50, { ...flex(j % 2 ? 'row' : 'row-reverse', 4 + j, j === 5 ? { layoutWrapType: 'wrap', layoutAlignItems: 'stretch' } : {}), ...sizing('fill', 'auto') });
    add(row, 'circle', x, y, 24, 24, sizing('fix', 'fix', j === 2 ? { layoutItemMargin: { m1: 2, m2: 6, m3: 2, m4: 6 }, layoutItemMarginType: 'multiple' } : {}));
    text(row, x, y, 120.7, phrases[(i + j) % 6], 13 + j, faces[(i + j) % 3], sizing(j === 5 ? 'fix' : 'fill', 'auto', { look: { letterSpacing: j === 3 ? '0.4' : '0', lineHeight: j === 4 ? '1.5' : '1.2', textAlign: j === 1 ? 'center' : 'left', textTransform: j === 2 ? 'uppercase' : 'none' } }));
    add(row, 'rect', x, y, 16.5, 16.5, sizing('fix', 'fix', j === 0 ? { layoutItemAbsolute: true, constraintsH: 'right', constraintsV: 'top' } : {}));
  }
  if (!booleans) boolean(board, x, y + 400, sizing(i % 2 ? 'fill' : 'fix', 'fix', { layoutItemMaxW: 200, layoutItemMinW: 20, layoutItemAlignSelf: 'end' }));
  add(board, 'rect', x, y + 420, 30, 30, sizing('fix', 'fix', { hidden: true, layoutItemZIndex: 2 }));
  const masked = add(board, 'group', x, y + 440, 80, 30, { maskedGroup: true, ...sizing('fix', 'fix', { layoutItemAlignSelf: 'start' }) });
  add(masked, 'rect', x - 20, y + 430, 200, 60);
  add(masked, 'rect', x, y + 440, 80, 30);
  grid(board, x, y + 500);
  grid(ROOT, x + 600, y);
  const group = add(ROOT, 'group', x + 600, y + 400, 200, 100);
  add(group, 'rect', x + 600, y + 400, 200, 100);
  text(group, x + 610, y + 410, 99.99998, phrases[i % 6], 15, faces[i % 3]);
  text(ROOT, x + 600, y + 700, 150, phrases[(i + 1) % 6], 18, faces[1], { rotation: 15 });
  text(ROOT, x + 800, y + 700, 10, phrases[(i + 2) % 6], 18, faces[2], { growType: 'auto-width' });
}
page.objects = objects;
fs.mkdirSync(path.join(to, 'fonts'), { recursive: true });
fs.writeFileSync(path.join(to, 'design.json'), JSON.stringify(file));
fs.writeFileSync(path.join(to, 'files.json'), JSON.stringify([{ id: file.id, name: 'Design', file: 'design.json' }]));
console.log(`${Object.keys(objects).length} layers`);
