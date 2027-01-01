// The operations of `do`, `edit`, `reset`, `switch` and `swap`, each one said with the page's own calls (its plugin API). Nothing is worked out here: the page does it.
// `penpot` is the plugin API of the page, `ctx` what it does not have (context.cljs): names, going to another page, and a few events of its panels.
let penpot, ctx;
/** The operations, with the page where they work. */
export const using = (page, more) => { penpot = page; ctx = more; return operations };
const no = (...why) => { throw new Error(why.join('')) };
const known = (e, ...keys) => { const odd = Object.keys(e).filter(k => k !== 'op' && !keys.includes(k)); if (odd.length) no('it does not take ', odd.join(', ')) };
const camel = k => k.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
const tidy = e => Object.fromEntries(Object.entries(e).map(([k, v]) => [camel(k), v]));
const list = v => Array.isArray(v) ? v : [v];

const paint = v => typeof v === 'string' ? { fillColor: v, fillOpacity: 1 } : v.libraryColor ? { ...ctx.color(v.libraryColor, v.library).asFill(), ...(v.opacity !== undefined && { fillOpacity: v.opacity }) } : v;
// A line can have another thickness at each side, and those ones win: when its thickness is given, they go.
const sides = ['strokeWidthTop', 'strokeWidthRight', 'strokeWidthBottom', 'strokeWidthLeft', 'strokeWidthType'];
const without = v => v.strokeWidth === undefined ? v : Object.fromEntries(Object.entries(v).filter(([k]) => !sides.includes(k)));
const line = v => without(lineOf(v));
const lineOf = v => v.libraryColor ? { ...ctx.color(v.libraryColor, v.library).asStroke(), ...Object.fromEntries(Object.entries(v).filter(([k]) => !['libraryColor', 'library'].includes(k))) } : v;
const blur = v => v === null ? null : typeof v === 'number' ? { value: v } : v;

const words = { fontFamily: String, fontWeight: String, fontStyle: String, fontSize: String, lineHeight: String, letterSpacing: String, textTransform: String, textDecoration: String, direction: String, align: String };
async function style(t, e) { // a text or a part of it; the family first, because the weights are the ones of the family
  for (const k of Object.keys(words)) if (e[k] !== undefined) { t[k] = words[k](e[k]); if (k === 'fontFamily') await ctx.settle() }
  if (e.fills) t.fills = e.fills.map(paint);
}

const plain = { name: 'name', opacity: 'opacity', blocked: 'blocked', proportionLock: 'proportionLock', blendMode: 'blendMode', fixedWhenScrolling: 'fixedWhenScrolling', hidden: 'hidden', growType: 'growType', verticalAlign: 'verticalAlign', flipX: 'flipX', flipY: 'flipY' };
const settable = new Set([...Object.keys(plain), ...Object.keys(words), 'text', 'runs', 'fills', 'strokes', 'shadows', 'blur', 'backgroundBlur', 'corners', 'clip', 'constraints', 'x', 'y', 'parentX', 'parentY', 'width', 'height', 'rotation', 'tokens', 'dropTokens', 'layout']);

async function set(s, e) {
  e = tidy(e); const odd = Object.keys(e).filter(k => !settable.has(k)); if (odd.length) no('not supported in set: ', odd.join(', '));
  if (!Object.keys(e).length) no('no change given');
  const isText = s.type === 'text', written = ['text', 'runs', 'growType', 'verticalAlign', ...Object.keys(words)].filter(k => e[k] !== undefined);
  if (written.length && !isText) no(s.name, ' is not a text: ', written.join(', '));
  if (e.name !== undefined) s.name = e.name;
  if (e.text !== undefined) { if (typeof e.text !== 'string' || !e.text) no('the text must have letters'); if (s.characters !== e.text) s.characters = e.text }
  if (e.runs) { if (!e.runs.length || e.runs.some(r => !r.text)) no('each run needs its text'); s.characters = e.runs.map(r => r.text).join('') }
  if (e.growType) s.growType = e.growType;
  if (isText) await style(s, e); else if (e.fills) s.fills = e.fills.map(paint);
  if (e.runs) { let at = 0; for (const { text, ...r } of e.runs) { if (Object.keys(r).length) await style(s.getRange(at, at + text.length), tidy(r)); at += text.length } }
  if (e.strokes) s.strokes = e.strokes.map(line);
  if (e.shadows) s.shadows = e.shadows;
  if (e.blur !== undefined) s.blur = blur(e.blur);
  if (e.backgroundBlur !== undefined) s.backgroundBlur = blur(e.backgroundBlur);
  if (Array.isArray(e.corners)) { if (e.corners.length !== 4) no('corners is a number or four numbers'); [s.borderRadiusTopLeft, s.borderRadiusTopRight, s.borderRadiusBottomRight, s.borderRadiusBottomLeft] = e.corners } else if (e.corners !== undefined) s.borderRadius = e.corners;
  if (e.clip !== undefined) { if (s.type !== 'board') no('clip is only for boards'); s.clipContent = e.clip }
  if (e.constraints?.h) s.constraintsHorizontal = e.constraints.h;
  if (e.constraints?.v) s.constraintsVertical = e.constraints.v;
  for (const [k, to] of Object.entries(plain)) if (!['name', 'growType', 'flipX', 'flipY'].includes(k) && e[k] !== undefined) s[to] = e[k];
  if (e.dropTokens) ctx.dropTokens(s.id, e.dropTokens);
  for (const [name, attrs] of Object.entries(e.tokens || {})) { await ctx.token(s.id, name, list(attrs)); await ctx.settle() }
  if (e.layout) { ctx.layout(s.id, e.layout); await ctx.settle() }
  if (e.width !== undefined || e.height !== undefined) { await ctx.settle(); s.resize(e.width ?? s.width, e.height ?? s.height) }
  if (e.rotation !== undefined) s.rotation = e.rotation;
  if (e.flipX !== undefined) s.flipX = e.flipX;
  if (e.flipY !== undefined) s.flipY = e.flipY;
  if (['x', 'y', 'parentX', 'parentY'].some(k => e[k] !== undefined)) { await ctx.settle(); for (const k of ['x', 'y', 'parentX', 'parentY']) if (e[k] !== undefined) s[k] = e[k] }
  await ctx.settle(); const left = ignored(s, e); if (left.length) no('Penpot has not taken it: ', left.join('; '));
}

// Penpot says nothing when it does not take a value (a width in a text that has the one of its words, a weight that its font does not have): what was
// asked is read again.
const number = v => typeof v === 'number' ? v : typeof v === 'string' && /^-?[0-9.]+(px)?$/.test(v) ? parseFloat(v) : null;
const nothing = v => v === undefined || v === null || v === '' || v === 'none' || v === false || (Array.isArray(v) && !v.length);
const same = (asked, is) => {
  if (nothing(asked) && nothing(is)) return true;
  if (Array.isArray(asked)) return is?.length === asked.length && asked.every((x, i) => same(x, is[i]));
  if (asked && typeof asked === 'object') return !!is && Object.entries(asked).every(([k, v]) => v === undefined || v === null || typeof v === 'object' || same(v, is[k]));
  const [a, b] = [number(asked), number(is)]; if (a !== null && b !== null) return Math.abs(a - b) < 0.02;
  return String(asked).replace(/\s+/g, '').toLowerCase() === String(is).replace(/\s+/g, '').toLowerCase();
};
const kebab = k => k.replace(/[A-Z]/g, c => `-${c.toLowerCase()}`);
/** The tokens that give an attribute of the letters. A family brings its weights and its style with it. */
const tokensOf = k => ({ fontFamily: ['font-family', 'font-families'], fontWeight: ['font-weight', 'font-weights', 'font-family', 'font-families'], fontStyle: ['font-weight', 'font-weights', 'font-family', 'font-families'], fontSize: ['font-size', 'font-sizes'], textTransform: ['text-case'] })[k] ?? [kebab(k)];
export function ignored(s, e) {
  const out = [], look = (what, asked, is) => { if (!same(asked, is)) out.push(`${what} is ${JSON.stringify(is) ?? 'nothing'} and not ${JSON.stringify(asked)}`) };
  const given = new Set(Object.values(e.tokens || {}).flatMap(list).map(kebab)), gives = (...attrs) => attrs.some(a => given.has(a)); // what a token gives is looked at as a token
  for (const [k, to] of Object.entries(plain)) if (e[k] !== undefined && !gives(kebab(k))) look(k, e[k], s[to]);
  if (e.text !== undefined && !e.runs) look('text', e.text, s.characters);
  if (e.runs) look('text', e.runs.map(r => r.text).join(''), s.characters);
  else if (!gives('typography')) for (const k of Object.keys(words)) if (e[k] !== undefined && !gives(...tokensOf(k))) look(k, e[k], s[k]);
  if (e.fills && !e.runs && !gives('fill')) look('fills', e.fills.map(paint), s.fills);
  if (e.strokes && ![...given].some(a => a.startsWith('stroke'))) look('strokes', e.strokes.map(line), s.strokes);
  if (e.shadows && !gives('shadow')) look('the number of shadows', e.shadows.length, s.shadows.length);
  if (e.blur !== undefined) look('blur', blur(e.blur)?.value ?? 0, s.blur?.value ?? 0);
  if (e.corners !== undefined && !gives('r1', 'r2', 'r3', 'r4', 'border-radius', 'radius')) look('corners', Array.isArray(e.corners) ? e.corners : Array(4).fill(e.corners), [s.borderRadiusTopLeft, s.borderRadiusTopRight, s.borderRadiusBottomRight, s.borderRadiusBottomLeft]);
  if (e.clip !== undefined) look('clip', e.clip, s.clipContent);
  if (e.constraints?.h) look('constraints h', e.constraints.h, s.constraintsHorizontal);
  if (e.constraints?.v) look('constraints v', e.constraints.v, s.constraintsVertical);
  for (const k of ['width', 'height']) if (e[k] !== undefined && !e.rotation && !gives(k, 'size')) look(k, e[k], s[k]);
  for (const k of ['x', 'y', 'parentX', 'parentY']) if (e[k] !== undefined && !e.rotation && !gives(k)) look(k, e[k], s[k]);
  if (e.rotation !== undefined) look('rotation', ((e.rotation % 360) + 360) % 360, ((s.rotation % 360) + 360) % 360);
  return out.concat(ctx.ignored(s.id, e.tokens || {}, e.layout));
}

async function move(s, { to, index, row, column }) {
  const parent = to === undefined ? s.parent : to === 'page' ? penpot.root : await ctx.shape(to); if (parent.$page && !ctx.samePage(s, parent)) no('a layer cannot go to another page');
  if (row !== undefined || column !== undefined) { if (!parent.grid) no(parent.name, ' has no grid'); parent.grid.appendChild(s, row, column) }
  else if (index !== undefined) parent.insertChild(index, s); else parent.appendChild(s);
  await ctx.settle(); if (parent.grid) { ctx.assignCells(parent.id); await ctx.settle() }
  if (s.parent?.id !== parent.id) no('Penpot has not put ', s.name, ' in ', parent.name); // inside itself, for one
}

async function place(s, e, id = s.id) { // a new layer: its name for the next operations, its parent and its other values
  ctx.name(e.as, id); const { op, as, to, index, row, column, page, component, library, props, type, ids, ...more } = e;
  if (to !== undefined && to !== 'page') { await move(s, { to, index, row, column }); await ctx.settle() }
  if (Object.keys(more).length) await set(s, more);
  return s;
}
const where = async e => e.to !== undefined && e.to !== 'page' ? await ctx.shape(e.to) : await ctx.page(e.page);
const shapes = async ids => { const l = []; for (const i of ids || no('ids are missing')) l.push(await ctx.shape(i)); return l };
const only = (e, s) => e.name === undefined ? place(s, { as: e.as }) : place(s, { as: e.as, name: e.name });

/** What each action of a link takes, besides its `type`; the first one is needed. */
const actions = {
  'navigate-to': ['destination', 'preserveScrollPosition', 'animation'],
  'open-overlay': ['destination', 'relativeTo', 'position', 'manualPositionLocation', 'closeWhenClickOutside', 'addBackgroundOverlay', 'animation'],
  'toggle-overlay': ['destination', 'relativeTo', 'position', 'manualPositionLocation', 'closeWhenClickOutside', 'addBackgroundOverlay', 'animation'],
  'close-overlay': ['destination', 'animation'], 'previous-screen': [], 'open-url': ['url'],
};
/** Penpot keeps an action that it does not understand as a link to nowhere, and says nothing. */
export const checkAction = a => {
  const takes = a && Object.hasOwn(actions, a.type) ? actions[a.type] : no('the action of a link has a type: ', Object.keys(actions).join(', '));
  const odd = Object.keys(a).filter(k => k !== 'type' && !takes.includes(k)); if (odd.length) no('the action ', a.type, ' does not take ', odd.join(', '));
  if (takes.length && a.type !== 'close-overlay' && !a[takes[0]]) no('the action ', a.type, ' needs ', takes[0]);
  return a;
};
const target = async a => a && { ...a, ...(a.destination && { destination: await ctx.shape(a.destination, true) }), ...(a.relativeTo && { relativeTo: await ctx.shape(a.relativeTo, true) }) };
const track = ['percent', 'flex', 'auto', 'fixed'];

// Penpot never takes a layer out of a copy: it hides it. When it is already hidden nothing would change, and it would look as if it had gone.
export const checkRemove = s => {
  let up = s.parent; while (up && !up.isComponentCopyInstance?.()) up = up.parent;
  if (up && s.hidden) no(s.name, ' is inside a copy (', up.name, ') and already hidden: Penpot only hides the layers of a copy, so it cannot be removed. If its component does not have it anymore, swap or reset the copy');
  return s;
};

// In a board without layout only the piece says where it is: Penpot gives the new one the size of its component, and it would come out of its frame.
const placeOf = s => s.parent && !s.parent.flex && !s.parent.grid || s.layoutChild?.absolute ? { x: s.x, y: s.y, width: s.width, height: s.height, across: s.constraintsHorizontal, down: s.constraintsVertical } : null;
async function hold(s, was) {
  if (!was) return;
  if (was.across) s.constraintsHorizontal = was.across;
  if (was.down) s.constraintsVertical = was.down;
  const other = (a, b) => Math.abs(a - b) > 0.01;
  if (other(s.width, was.width) || other(s.height, was.height)) { s.resize(was.width, was.height); await ctx.settle() }
  if (other(s.x, was.x) || other(s.y, was.y)) { s.x = was.x; s.y = was.y; await ctx.settle() }
}

// What was put in the old piece goes with the new one: its name, its size, its links, that it fills its place, the tokens of its margin and the corners of its place,
// and what the copy says of the layers that both have. Its lines go with its size.
async function change(s, c) {
  const held = placeOf(s);
  const up = s.parent, at = up.children.findIndex(k => k.id === s.id), name = ctx.givenName(s.id), links = s.interactions.map(i => ({ trigger: i.trigger, action: i.action, delay: i.delay }));
  const fills = ['horizontalSizing', 'verticalSizing'].filter(k => s.layoutChild?.[k] === 'fill');
  const tokens = ctx.placeTokens(s.id), corners = ctx.placeCorners(s.id), size = ctx.givenSize(s.id);
  if (up.grid) { ctx.assignCells(up.id); await ctx.settle() } // a piece without a cell would take the one of another
  const said = ctx.said(s.id);
  s.swapComponent(c); await ctx.settle(); const now = up.children[at]; if (now?.component()?.id !== c.id) no('Penpot has not put the new component');
  await hold(now, held); await ctx.giveSize(now.id, size);
  if (name && now.name !== name) now.name = name;
  if (!now.interactions.length) for (const l of links) now.addInteraction(l.trigger, l.action, l.delay ?? undefined);
  for (const k of fills) if (now.layoutChild && now.layoutChild[k] !== 'fill') now.layoutChild[k] = 'fill';
  ctx.givePlaceTokens(now.id, tokens); ctx.giveCorners(now.id, corners);
  await ctx.settle(); await ctx.giveBack(said, now.id); await ctx.thinInside(now.id); return now;
}

export const operations = {
  async set(e) { const { op, id, as, ...more } = e; await set(await ctx.shape(id), more) },
  async move(e) { known(e, 'id', 'to', 'index', 'row', 'column'); await move(await ctx.shape(e.id), e) },
  async order(e) {
    known(e, 'id', 'at', 'index', 'children'); const s = await ctx.shape(e.id);
    if (e.children) s.children = await shapes(e.children); else if (e.index !== undefined) s.parent.insertChild(e.index, s);
    else (({ front: () => s.bringToFront(), back: () => s.sendToBack(), forward: () => s.bringForward(), backward: () => s.sendBackward() })[e.at] || no('at is front, back, forward or backward'))();
  },
  async remove(e) { known(e, 'id', 'ids'); const all = await shapes(e.ids || [e.id]); all.forEach(checkRemove); for (const s of all) s.remove() },
  async duplicate(e) { known(e, 'id', 'as'); const s = (await ctx.shape(e.id)).clone(); ctx.name(e.as, s.id) },
  async style(e) {
    const { op, id, of, from, to, ...more } = e, s = await ctx.shape(id); if (s.type !== 'text') no(s.name, ' is not a text'); const all = s.characters;
    let a = from, b = to; if (of !== undefined) { a = all.indexOf(of); if (a < 0) no('the text does not have "', of, '"'); if (a !== all.lastIndexOf(of)) no('"', of, '" is more than once in the text: use from and to'); b = a + of.length }
    if (!(a >= 0 && b > a && b <= all.length)) no('from and to are places in the text (0 to ', all.length, ')');
    if (!Object.keys(more).length) no('no style given'); await style(s.getRange(a, b), tidy(more));
  },
  async board(e) { await where(e); await place(penpot.createBoard(), e) },
  async rectangle(e) { await where(e); await place(penpot.createRectangle(), e) },
  async ellipse(e) { await where(e); await place(penpot.createEllipse(), e) },
  async text(e) { await where(e); const w = e.runs ? e.runs.map(r => r.text).join('') : e.text; if (typeof w !== 'string' || !w) no('a new text needs its words'); const { text, ...more } = e; await place(penpot.createText(w), more) },
  async path(e) {
    if (e.id) { known(e, 'id', 'd'); (await ctx.shape(e.id)).d = e.d; return }
    await where(e); const s = penpot.createPath(); s.d = e.d || no('d is missing'); const { d, ...more } = e; await place(s, more);
  },
  async svg(e) { await where(e); const { svg, ...more } = e, s = penpot.createShapeFromSvg(svg || no('svg is missing')); await ctx.settle(); await place(await ctx.shape(s.id), more) },
  async layout(e) {
    known(e, 'id', 'type', 'layout'); const s = await ctx.shape(e.id); if (s.type !== 'board') no('only a board can have a layout'); if (s.flex || s.grid) no(s.name, ' has a layout already');
    if (e.type === 'flex') s.addFlexLayout(); else if (e.type === 'grid') s.addGridLayout(); else no('type is flex or grid');
    await ctx.settle(); if (e.layout) ctx.layout(s.id, e.layout);
  },
  async track(e) {
    known(e, 'id', 'kind', 'do', 'index', 'type', 'value', 'to', 'content'); const s = await ctx.shape(e.id), g = s.grid || no(s.name, ' has no grid'), row = e.kind === 'row' || (e.kind !== 'column' && no('kind is row or column')), now = row ? g.rows : g.columns;
    if (e.type && !track.includes(e.type)) no('type is ', track.join(', ')); if (e.do !== 'add' && !(e.index >= 0 && e.index < now.length)) no('there are ', now.length, ' ', e.kind, 's, from 0');
    if (e.do === 'add') { if (e.index === undefined) row ? g.addRow(e.type, e.value) : g.addColumn(e.type, e.value); else row ? g.addRowAtIndex(e.index, e.type, e.value) : g.addColumnAtIndex(e.index, e.type, e.value) }
    else if (e.do === 'remove') row ? g.removeRow(e.index) : g.removeColumn(e.index);
    else if (e.do === 'change') { const t = now[e.index], v = [e.index, e.type || t.type, e.value ?? t.value]; row ? g.setRow(...v) : g.setColumn(...v) }
    else if (e.do === 'move') ctx.moveTrack(s.id, e.kind, e.index, e.to, e.content !== false); else no('do is add, remove, change or move');
  },
  async cell(e) {
    e = tidy(e); known(e, 'id', 'position', 'row', 'column', 'rowSpan', 'columnSpan', 'areaName', 'alignSelf', 'justifySelf'); const s = await ctx.shape(e.id), c = s.layoutCell || no(s.name, ' has no cell');
    for (const k of ['position', 'row', 'column', 'rowSpan', 'columnSpan', 'areaName', 'alignSelf', 'justifySelf']) if (e[k] !== undefined) { c[k] = e[k]; await ctx.settle() }
  },
  async group(e) { known(e, 'ids', 'name', 'as'); const s = penpot.group(await shapes(e.ids)); await ctx.settle(); await only(e, s) },
  async mask(e) { known(e, 'id', 'ids', 'name', 'as'); const s = e.ids ? penpot.group(await shapes(e.ids)) : await ctx.shape(e.id); await ctx.settle(); s.makeMask(); await only(e, s) },
  async unmask(e) { known(e, 'id'); (await ctx.shape(e.id)).removeMask() },
  async boolean(e) { known(e, 'ids', 'type', 'name', 'as'); const s = penpot.createBoolean(e.type, await shapes(e.ids)); await ctx.settle(); await only(e, s) },

  async copy(e) { await where(e); const s = ctx.component(e.component, { library: e.library, props: e.props }).instance(); await ctx.settle(); await place(s, e) },
  async detach(e) { known(e, 'id'); (await ctx.shape(e.id)).detach() },
  async 'update-main'(e) { known(e, 'id'); (await ctx.shape(e.id)).updateMain() },
  async swap(e) { known(e, 'id', 'component', 'props', 'library'); const s = await ctx.shape(e.id), c = ctx.component(e.component, { library: e.library, props: e.props, like: e.id }); if (c.id !== s.component()?.id) await change(s, c) },
  // A piece drawn by hand that is what a component draws: a copy takes its place, with all that the piece has inside.
  async replace(e) {
    known(e, 'id', 'component', 'props', 'library', 'into', 'as'); const s = await ctx.shape(e.id), up = s.parent; if (s.component()) no(s.name, ' is a copy already: use swap');
    const c = ctx.component(e.component, { library: e.library, props: e.props }), at = up.children.findIndex(k => k.id === s.id), n = c.instance(); await ctx.settle();
    up.insertChild(at, n); await ctx.settle(); if (n.parent?.id !== up.id) no('Penpot has not put the copy in ', up.name);
    await ctx.takePlaces(s.id, n.id, e.into || {}); (await ctx.shape(s.id)).remove(); await ctx.settle(); ctx.name(e.as, n.id);
  },
  // A piece that follows a layer that its component does not have anymore: it follows the one that it has now. Penpot takes such a piece away when it is swapped.
  // Penpot takes the token of the colour of a line off when its thickness is written: it is given to `set` again after it
  async 'line-width'(e) {
    known(e, 'id', 'width'); const s = await ctx.shape(e.id), { strokeWidthTop, strokeWidthRight, strokeWidthBottom, strokeWidthLeft, strokeWidthType, ...o } = s.strokes[0];
    s.strokes = [Object.fromEntries(Object.entries({ ...o, strokeWidth: e.width }).filter(([, v]) => v != null))];
    await ctx.settle(); if (Math.abs(s.strokes[0].strokeWidth - e.width) > 0.001) no('the line did not change ', e.id);
  },
  async 'follow-again'(e) { known(e, 'id'); await ctx.pageOf(e.id); ctx.followAgain(e.id) },
  async switch(e) {
    known(e, 'id', 'values'); if (!ctx.variant(e.id)) no('it is not a copy of a component with variants');
    const s = await ctx.shape(e.id), c = ctx.variantWith(e.id, e.values || no('values are missing')); if (c.id === s.component()?.id) return;
    if (s.parent.grid) { ctx.assignCells(s.parent.id); await ctx.settle() }
    const said = ctx.said(e.id); s.swapComponent(c); await ctx.settle();
    if ((await ctx.shape(e.id)).component()?.id !== c.id) no('Penpot has not put the variant');
    await ctx.giveBack(said, e.id);
  },
  // As the page does: everything of its own goes. `keep`: the words, what is hidden and the names are put again after it.
  async reset(e) { known(e, 'id', 'ids', 'keep'); await ctx.reset(e.ids || [e.id], e.keep ? list(e.keep === true ? ['text', 'hidden', 'name'] : e.keep) : []) },

  // The drawing of a copy that is painted away from its box goes back into it: the ones inside of `ids`, or all the file.
  async redraw(e) { known(e, 'id', 'ids'); await ctx.redraw(e.ids || (e.id ? [e.id] : [])) },

  // A page as it is when a person opens it: the values of its tokens, its texts measured and its boards laid out.
  async 'lay-out'(e) { known(e, 'page'); await ctx.layOut(e.page || no('page is missing')) },

  async component(e) {
    known(e, 'id', 'ids', 'as', 'name'); const c = penpot.library.local.createComponent(await shapes(e.ids || [e.id])); await ctx.settle();
    ctx.name(e.as, c.id); ctx.name(e.as && e.as + '.main', c.mainInstance().id); if (e.name) ctx.rename(c.id, e.name);
  },
  async 'edit-component'(e) { known(e, 'component', 'id', 'name', 'annotation'); const c = ctx.component(e.component || ctx.componentOf(e.id), { own: true }); await ctx.pageOf(c.mainInstance().id); if (e.annotation !== undefined) c.annotation = e.annotation || null; if (e.name) ctx.rename(c.id, e.name) },
  async 'to-variants'(e) {
    known(e, 'component', 'as'); const c = ctx.component(e.component || no('component is missing'), { own: true }); if (c.isVariant()) no(c.name, ' is a variant already'); await ctx.pageOf(c.mainInstance().id);
    const full = [c.path, c.name].filter(Boolean).join(' / ');
    c.transformInVariant(); await ctx.settle();
    // Penpot can leave a component with a path only with its path: `Cards / card` as `Cards`
    if ([c.path, c.name].filter(Boolean).join(' / ') !== full) { ctx.rename(c.id, full); await ctx.settle() }
    const v = c.variants, other = v.variantComponents().find(x => x.id !== c.id);
    ctx.name(e.as, c.mainInstance().parent.id); ctx.name(e.as && e.as + '.second', other?.id); ctx.name(e.as && e.as + '.second.main', other?.mainInstance().id);
  },
  async combine(e) { known(e, 'components', 'as'); const l = (e.components || []).map(c => ctx.component(c, { own: true }).mainInstance()); if (l.length < 2) no('it takes two or more components'); await ctx.pageOf(l[0].id); const s = l[0].combineAsVariants(l.slice(1).map(x => x.id)); await ctx.settle(); ctx.name(e.as, s.id) },
  async 'add-variant'(e) {
    known(e, 'component', 'id', 'props', 'as'); const c = ctx.component(e.component || ctx.componentOf(e.id), { own: true }); if (!c.isVariant()) no(c.name, ' is not a variant: use to-variants first'); await ctx.pageOf(c.mainInstance().id);
    const from = { ...c.variantProps }, was = new Set(c.variants.variantComponents().map(x => x.id)); c.addVariant(); await ctx.settle(); const n = c.variants.variantComponents().find(x => !was.has(x.id)) || no('the page did not make the variant');
    ctx.name(e.as, n.id); ctx.name(e.as && e.as + '.main', n.mainInstance().id);
    // Penpot gives the new one a value of its own, as `Value 2`: with `props` it is the copied one with those values, and nothing else
    if (e.props) {
      const asked = Object.fromEntries(Object.entries(e.props).map(([k, x]) => [ctx.properties(c.id).find(p => p.toLowerCase() === k.toLowerCase()) || k, x]));
      await values(n, { ...from, ...asked });
      const same = x => JSON.stringify(ctx.properties(c.id).map(p => String(x.variantProps[p])));
      if (c.variants.variantComponents().some(x => x.id !== n.id && same(x) === same(n))) no('there is a variant with those values already: say in props what is new');
    }
  },
  async property(e) {
    known(e, 'id', 'component', 'add', 'remove', 'rename', 'value'); const c = ctx.component(e.component || ctx.componentOf(e.id), { own: true }), v = c.variants || no('no variants there'); await ctx.pageOf(c.mainInstance().id);
    const pos = n => { const l = ctx.properties(c.id), i = typeof n === 'number' ? n : l.findIndex(p => p.toLowerCase() === String(n).toLowerCase()); if (!(i >= 0 && i < l.length)) no('no property ', n); return i };
    if (e.add) { v.addProperty(); await ctx.settle(); if (typeof e.add === 'string') v.renameProperty(ctx.properties(c.id).length - 1, e.add) }
    else if (e.remove !== undefined) v.removeProperty(pos(e.remove)); else if (e.rename) v.renameProperty(pos(e.rename[0]), e.rename[1]); else if (e.value) await values(c, e.value); else no('property: add, remove, rename or value');
  },

  async link(e) { known(e, 'id', 'event', 'delay', 'action'); checkAction(e.action); const s = await ctx.shape(e.id), n = s.interactions.length; if (ctx.linked(e.id, e)) return; s.addInteraction(e.event || 'click', await target(e.action), e.delay); await ctx.settle(); if (s.interactions.length === n) no('the page did not take the link') },
  async unlink(e) { known(e, 'id', 'index'); const s = await ctx.shape(e.id), i = s.interactions[e.index] || no('there are ', s.interactions.length, ' links, from 0'); s.removeInteraction(i) },

  async 'new-page'(e) { known(e, 'name', 'background', 'index', 'as'); const p = penpot.currentFile.createPage(); await ctx.settle(); ctx.name(e.as || '$page', p.id); await page(p.id, e) },
  async 'set-page'(e) { known(e, 'page', 'name', 'background', 'index'); await page(ctx.pageId(e.page), e) },
  async 'remove-page'(e) { known(e, 'page'); await ctx.removePage(ctx.pageId(e.page)) },
  async 'duplicate-page'(e) { known(e, 'page', 'name', 'background', 'index', 'as'); const id = await ctx.duplicatePage(ctx.pageId(e.page)); ctx.name(e.as || '$page', id); await page(id, e) },

  async color(e) { const c = e.id ? ctx.color(e.id) : penpot.library.local.createColor(); if (!e.id) await ctx.settle(); ctx.name(e.as, c.id); if (e.name) ctx.renameAsset(c, e.name); if (e.color) c.color = e.color; if (e.opacity !== undefined) c.opacity = e.opacity; if (e.gradient) c.gradient = e.gradient },
  async 'remove-color'(e) { known(e, 'id'); ctx.color(e.id).remove() },
  async typography(e) { const { op, id, as, name, ...more } = e, t = id ? ctx.typography(id) : penpot.library.local.createTypography(); if (!id) await ctx.settle(); ctx.name(as, t.id); if (name) ctx.renameAsset(t, name); for (const [k, v] of Object.entries(tidy(more))) { if (!(k in words)) no('a typography does not take ', k); t[k] = String(v) } },
  async 'remove-typography'(e) { known(e, 'id'); ctx.typography(e.id).remove() },
  async 'apply-typography'(e) { known(e, 'id', 'typography', 'library'); ctx.typography(e.typography, e.library).applyToText(await ctx.shape(e.id)) },

  async token(e) {
    known(e, 'set', 'name', 'type', 'value', 'description', 'rename', 'remove'); const s = tokenSet(e.set), t = s.tokens.find(t => t.name === e.name);
    if (e.remove) return (t || no('no token ', e.name, ' in ', e.set)).remove();
    if (!t) return void s.addToken({ type: e.type || no('type is missing'), name: e.name, value: e.value ?? no('value is missing'), ...(e.description && { description: e.description }) });
    if (e.type && e.type !== t.type) no('a token does not change its type: remove it and make it again');
    if (e.value !== undefined) t.value = e.value; if (e.description !== undefined) t.description = e.description; if (e.rename) { t.name = e.rename; await ctx.settle(); ctx.repointTokens({ [e.name]: e.rename }) }
  },
  // Many at once, in every set, with one pass over the layers
  async 'rename-tokens'(e) {
    known(e, 'renames'); const all = e.renames || no('renames is missing'), found = new Set();
    for (const s of penpot.library.local.tokens.sets) for (const t of s.tokens) if (all[t.name]) { found.add(t.name); t.name = all[t.name] }
    for (const old of Object.keys(all)) if (!found.has(old)) no('no token ', old);
    await ctx.settle(); ctx.repointTokens(all);
  },
  // In a file that takes its tokens from a library, after they got other names there
  async 'repoint-tokens'(e) { known(e, 'renames'); ctx.repointTokens(e.renames || no('renames is missing')) },
  async 'token-set'(e) {
    known(e, 'name', 'rename', 'remove', 'on'); const all = penpot.library.local.tokens, s = all.sets.find(s => s.name === e.name);
    if (e.remove) return tokenSet(e.name).remove(); if (e.rename) return void (tokenSet(e.name).name = e.rename); if (s && e.on === undefined) no('there is a set ', e.name);
    const n = s || all.addSet({ name: e.name }); await ctx.settle(); if (e.on !== undefined && n.active !== e.on) n.active = e.on;
  },
  async 'tokens-from'(e) { known(e, 'library'); ctx.tokensFrom(e.library) },
  async theme(e) {
    known(e, 'name', 'sets', 'on', 'rename', 'remove'); const all = penpot.library.local.tokens, cut = n => { const i = n.lastIndexOf('/'); return [i < 0 ? '' : n.slice(0, i).trim(), n.slice(i + 1).trim()] }, [group, name] = cut(e.name), old = all.themes.find(t => t.group === group && t.name === name);
    if (e.remove) return (old || no('no theme ', e.name)).remove(); if (e.rename && !old) no('no theme ', e.name); const t = old || all.addTheme({ group, name }); await ctx.settle();
    if (e.rename) { const [g, n] = cut(e.rename); if (g !== t.group) t.group = g; if (n !== t.name) t.name = n; await ctx.settle() }
    if (e.sets) { const want = e.sets.map(tokenSet), has = t.activeSets; for (const s of has) if (!want.some(w => w.id === s.id)) { t.removeSet(s); await ctx.settle() } for (const s of want) if (!has.some(h => h.id === s.id)) { t.addSet(s); await ctx.settle() } }
    if (e.on !== undefined && t.active !== e.on) t.active = e.on;
  },
  async 'plugin-data'(e) {
    known(e, 'id', 'page', 'component', 'namespace', 'plugin', 'key', 'value', 'was'); if (typeof e.key !== 'string' || !e.key) no('key is missing');
    ctx.pluginData(e.id ? (await ctx.shape(e.id)).id : null, e.page ? ctx.pageId(e.page) : null, e.component ? ctx.component(e.component, { own: true }).id : null, e.namespace ? 'shared' : e.plugin ? 'plugin' : no('namespace is missing'), e.namespace || e.plugin, e.key, e.value ?? null, e.was);
  },
};
const tokenSet = n => penpot.library.local.tokens.sets.find(s => s.name === n || s.id === n) || no('no set of tokens ', n);
async function values(c, v) { for (const [k, x] of Object.entries(v)) { const i = ctx.properties(c.id).findIndex(p => p.toLowerCase() === k.toLowerCase()); if (i < 0) no('no property ', k); c.setVariantProperty(i, String(x)); await ctx.settle() } }
async function page(id, e) { if (e.name) ctx.renamePage(id, e.name); if (e.background) ctx.background(id, e.background); if (e.index !== undefined) ctx.movePage(id, e.index) }
