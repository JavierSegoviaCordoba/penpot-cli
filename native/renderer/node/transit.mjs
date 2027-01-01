// The page of an invented design (node/design.mjs) in the form that the program in Rust reads, which is the one of the server.
//
//   node node/transit.mjs <design.json> <page.transit>
import fs from 'node:fs';

const [from, to] = process.argv.slice(2), file = JSON.parse(fs.readFileSync(from, 'utf8'));
const kebab = name => name.replace(/[A-Z]/g, letter => `-${letter.toLowerCase()}`);
const isId = value => typeof value === 'string' && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(value);
// In a layer the names are keywords; inside of a text, and in what is written here as it is, they are not.
const plain = new Set(['name', 'content', 'fill-color', 'fills']), records = { selrect: 'rect', transform: 'matrix', 'transform-inverse': 'matrix' };
const kinds = { M: 1, L: 2, Z: 4 };

function lines(text) {
  const parts = text.match(/[MLZ][^MLZ]*/g), bytes = Buffer.alloc(28 * parts.length);
  parts.forEach((part, i) => {
    const [x, y] = part === 'Z' ? [0, 0] : part.slice(1).split(',').map(Number);
    bytes.writeInt16LE(kinds[part[0]], 28 * i);
    bytes.writeFloatLE(x, 28 * i + 20);
    bytes.writeFloatLE(y, 28 * i + 24);
  });
  return ['~#penpot/path-data', `~b${bytes.toString('base64')}`];
}

const map = (object, value) => ['^ ', ...Object.entries(object).filter(([, v]) => v !== undefined).flatMap(([key, v]) => [isId(key) ? `~u${key}` : `~:${kebab(key)}`, value(kebab(key), v)])];
const node = (key, value) => {
  if (isId(value)) return `~u${value}`;
  if (key === 'fills') return ['~#penpot/fills', value.map(fill => map(fill, (_, v) => v))];
  if (Array.isArray(value)) return value.map(one => node('', one));
  return value && typeof value === 'object' ? map(value, node) : value;
};
const attribute = type => (key, value) => {
  if (key === 'content') return type === 'text' ? node(key, value) : lines(value);
  if (key === 'points') return value.map(point => ['~#point', map(point, (_, v) => v)]);
  if (records[key]) return [`~#${records[key]}`, map(value, (_, v) => v)];
  if (plain.has(key)) return node(key, value);
  if (isId(value)) return `~u${value}`;
  if (Array.isArray(value)) return value.map(one => attribute(type)('', one));
  if (value && typeof value === 'object') return map(value, attribute(type));
  return typeof value === 'string' ? `~:${value}` : value;
};

const { objects, id } = Object.values(file.data.pagesIndex)[0];
const layers = map(objects, (_, layer) => ['~#shape', map(layer, attribute(layer.type))]);
const page = ['^ ', '~:id', `~u${id}`, '~:name', 'Page', '~:objects', layers];
fs.writeFileSync(to, JSON.stringify(['^ ', '~:id', `~u${file.id}`, '~:data', ['^ ', '~:pages', [`~u${id}`], '~:pages-index', ['^ ', `~u${id}`, page]]]));
