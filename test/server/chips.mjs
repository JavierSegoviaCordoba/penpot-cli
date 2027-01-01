// A small invented library for the proofs of copies that change: icons with a drawing in one colour, and a chip with variants.
import { does, run } from './program.mjs';
import { layers, project } from './server.mjs';

const line = { strokeColor: '#111111', strokeWidth: 2, strokeOpacity: 1, strokeStyle: 'solid', strokeAlignment: 'center' };
const row = id => ({ op: 'layout', id, type: 'flex', layout: { 'layout-flex-dir': 'row' } });
const token = (name, type, value) => ({ op: 'token', set: 'core', name, type, value });
const icon = (name, x, size) => [
  { op: 'board', page: 'Page 1', as: `$${name}`, name: `Icons / ${name}`, x, y: 0, width: size, height: size },
  { op: 'rectangle', to: `$${name}`, as: `$${name}Glyph`, name: 'glyph', x: x + 4, y: 4, width: size - 8, height: size - 8, fills: [], strokes: [line], constraints: { h: 'scale', v: 'scale' } },
  { op: 'set', id: `$${name}Glyph`, tokens: { 'color.line': ['stroke-color'] } }, { op: 'component', id: `$${name}`, as: `$${name}Icon` },
];

/** A file with `Icons / star`, `Icons / moon` (bigger), `Icons / sun` and `Chips / chip`: State Off or On, Size S or L. The one with On and S has other words. */
export async function chips(name) {
  run(['create', project, name]);
  const file = `${project}/${name}`;
  does(file, [
    { op: 'token-set', name: 'core', on: true }, token('size.icon', 'sizing', '20'), token('size.same', 'sizing', '24'),
    token('color.line', 'color', '#111111'), token('color.accent', 'color', '#cc3300'), token('color.same', 'color', '#111111'),
    ...icon('star', 0, 24), ...icon('moon', 50, 32), ...icon('sun', 100, 24),
    { op: 'board', page: 'Page 1', as: '$chip', name: 'Chips / chip', x: 0, y: 100, width: 220, height: 40, fills: ['#dddddd'] }, row('$chip'),
    ...['first', 'second', 'third'].map(piece => ({ op: 'copy', component: '$starIcon', to: '$chip', name: piece })),
    { op: 'text', to: '$chip', name: 'label', text: 'Words', fontSize: '14', fills: ['#111111'] },
    { op: 'component', id: '$chip', as: '$off' }, { op: 'to-variants', component: '$off', as: '$chips' },
    { op: 'property', id: '$chips', rename: [0, 'State'] }, { op: 'property', id: '$chips', add: 'Size' },
    { op: 'property', component: '$off', value: { State: 'Off', Size: 'S' } }, { op: 'property', component: '$chips.second', value: { State: 'On', Size: 'S' } },
    { op: 'add-variant', component: '$off', props: { State: 'On', Size: 'L' }, as: '$large' }, { op: 'set', id: '$large.main', fills: ['#aaccee'] },
  ]);
  does(file, [{ op: 'set', id: (await labelOf(file, 'On, S')).id, text: 'Other words' }]);
  return file;
}

/** The words of one of the variants, as `On, S`. */
export async function labelOf(file, variant) {
  const all = await layers(file), main = all.find(layer => layer.mainInstance && layer.variantName === variant);
  return all.find(layer => layer.parentId === main.id && layer.type === 'text');
}

/** The layers of a copy by their names, as `icon > glyph`, and the names of its pieces in the order that is seen. */
export async function inside(file, name) {
  const byId = new Map((await layers(file)).map(layer => [layer.id, layer])), copy = [...byId.values()].find(layer => layer.name === name), all = { [name]: copy };
  const walk = (layer, way) => { for (const id of layer.shapes ?? []) { const child = byId.get(id), at = [...way, child.name]; all[at.join(' > ')] = child; walk(child, at); } };
  walk(copy, []);
  return { all, order: copy.shapes.map(id => byId.get(id).name).reverse() };
}
