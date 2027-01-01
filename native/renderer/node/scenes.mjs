// Invented shapes for the proof and for the measures: no one's design.
import { ask, layOut, load, measure, root } from './shapes.mjs';

const words = 'A short note for John Doe about the seats, the prices and the hours of a trip that nobody has booked yet'.split(' ');
const phrase = (from, count) => Array.from({ length: count }, (_, i) => words[(from + i) % words.length]).join(' ');
const text = (id, parent, width, content, more) => ({ id, parent, type: 'text', grow: 'auto-height', x: 0, y: 0, width, height: 10, paragraphs: [{ spans: [{ text: content, size: 14 }] }], ...more });
const box = (id, parent, width, height, more) => ({ id, parent, type: 'rect', x: 0, y: 0, width, height, ...more });

/** A flex board, a grid, and a text with automatic height in two widths. `font`: another one, already in the renderer. */
export function small(renderer, font) {
  load(renderer, [
    { id: root, parent: root, type: 'frame', x: 0, y: 0, width: 0.01, height: 0.01, children: [1, 10, 20, 21, 22, 30, 31] },
    { id: 1, parent: root, type: 'frame', flex: 'row', gap: 7.5, padding: [8, 12, 8, 12], align: 2, x: 10, y: 20, width: 333, height: 90, v: 'auto', children: [4, 3, 2] },
    box(2, 1, 40, 30),
    text(3, 1, 100, phrase(0, 9), { h: 'fill' }),
    box(4, 1, 55.5, 20, { h: 'fill', v: 'fill', minimum: 60, margin: [1, 2, 3, 4] }),
    { id: 10, parent: root, type: 'frame', x: 400, y: 20, width: 401, height: 207, children: [13, 12, 11], grid: {
      columns: [['flex', 1], ['flex', 2], ['fixed', 64]], rows: [['auto', 0], ['percent', 30]], gap: 6, padding: [5, 5, 5, 5],
      cells: [{ row: 1, column: 1, id: 11 }, { row: 1, column: 2, span: 2, id: 12 }, { row: 2, column: 1 }, { row: 2, column: 2, id: 13 }, { row: 2, column: 3 }],
    } },
    box(11, 10, 30, 30, { h: 'fill' }),
    text(12, 10, 50, phrase(4, 14), { h: 'fill' }),
    box(13, 10, 20, 20, { h: 'fill', v: 'fill' }),
    text(20, root, 120, phrase(0, 20)),
    text(21, root, 241.3, phrase(0, 20)),
    text(22, root, 163.7, '', { paragraphs: [
      { lineHeight: 1.45, letterSpacing: 0.3, spans: [{ text: 'Título con acentos, ', size: 22 }, { text: 'fi fl AV To — «cita» 1.234,50 €', size: 13.5, ...font }] },
      { spans: [{ text: phrase(3, 12), size: 12, ...font }] },
    ] }),
    { id: 30, parent: root, type: 'circle', x: 10, y: 300, width: 80, height: 61.5 },
    { id: 31, parent: root, type: 'circle', x: 60.3, y: 310, width: 50, height: 50 },
  ]);
  const texts = Object.fromEntries([3, 12, 20, 21, 22].map(id => [id, measure(renderer, id)]));
  const moved = { asked: layOut(renderer, [[1], [10]]), wider: layOut(renderer, [[1, [1.5, 0, 0, 1, -5, 0]], [10, [0.75, 0, 0, 1.25, 100, -5]]]) };
  ask(renderer, { text: 22, layers: [20, 22, 30], union: [30, 31], picture: 22 });
  return { texts, moved };
}

/** Many cards in columns: `count` layers more or less, a quarter of them texts. */
export function many(renderer, count) {
  const shapes = [{ id: root, parent: root, type: 'frame', x: 0, y: 0, width: 0.01, height: 0.01, children: [] }], boards = [], texts = [];
  let id = 0;
  const put = shape => { shapes.push(shape); return shape.id; };
  while (shapes.length < count) {
    const column = ++id, board = { id: column, parent: root, type: 'frame', flex: 'column', gap: 8, padding: [16, 16, 16, 16], x: column * 3, y: 0, width: 360, height: 900, v: 'auto', children: [] };
    shapes[0].children.push(put(board));
    boards.push([column]);
    for (let i = 0; i < 12; i++) {
      const card = { id: ++id, parent: column, type: 'frame', flex: 'row', gap: 6, padding: [8, 8, 8, 8], align: 2, x: 0, y: 0, width: 200, height: 50, h: 'fill', v: 'auto', children: [] };
      board.children.push(put(card));
      boards.push([card.id]);
      const inside = [box(++id, card.id, 24, 24), text(++id, card.id, 100, phrase(id, 4 + id % 9), { h: 'fill' }), box(++id, card.id, 16, 16)];
      card.children.push(...inside.map(put).reverse());
      texts.push(inside[1].id);
    }
  }
  load(renderer, shapes);
  return { shapes: shapes.length, texts: texts.map(one => measure(renderer, one).height), moved: layOut(renderer, boards).size };
}
