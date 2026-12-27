// Every command: what it takes, what it says and what it asks to the program.
import fs from 'node:fs';
import path from 'node:path';
import * as accounts from './account.mjs';
import { extensionCommand } from './extensions/commands.mjs';
import { guarded, guardedPiece, marksOfAll } from './extensions/data.mjs';
import { about, textsIn } from './extensions/languages.mjs';
import { faultsOf } from './extensions/rules.mjs';
import { known, loadAll } from './extensions/store.mjs';
import { inFolder } from './names.mjs';
import { Refusal, exits, looks, part, pieces, report, say, state, table } from './print.mjs';

const slashes = file => path.resolve(file).replaceAll('\\', '/');
const readJson = file => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch (error) { throw new Refusal(`${file}: ${error.message}`); } };
const seconds = n => `${(n || 0).toFixed(1)} s`;
const list = text => (text || '').split(',').map(x => x.trim()).filter(Boolean);
const pairs = text => text && Object.fromEntries(list(text).map(x => { const i = x.indexOf('='); if (i < 1) throw new Refusal(`"${x}" is not property=value`); return [x.slice(0, i), x.slice(i + 1)]; }));
const variant = v => (v ? ` ${Object.entries(v).map(x => x.join('=')).join(', ')}` : '');
/** An answer that only reads: a mistake is said and nothing else. */
const read = r => { if (r.error) throw new Refusal(r.error); return r; };

/** Pictures and drawings are written from where the list of operations is. */
function beside(value, folder) {
  if (Array.isArray(value)) return value.map(x => beside(x, folder));
  if (!value || typeof value !== 'object') return value;
  return Object.fromEntries(Object.entries(value).map(([k, v]) => {
    if (k === 'image' && typeof v === 'string') return [k, slashes(path.join(folder, v))];
    if (k === 'svg' && typeof v === 'string' && v.endsWith('.svg')) return [k, fs.readFileSync(path.resolve(folder, v), 'utf8')];
    return [k, beside(v, folder)];
  }));
}
const operations = file => beside(readJson(file), path.dirname(path.resolve(file)));

/** What a copy keeps when it goes back to its component: everything of a person if nothing is said, `none`, or some of text, name and hidden. */
const keeping = x => (x === undefined || x === true ? true : x === 'none' || x === false ? false : Array.isArray(x) ? x : list(x));

/** The names of files of a job are changed for their ids, and the lists that are in other files are read. */
async function tidyPiece(piece, folder, names) {
  if (!piece) return piece;
  const x = { ...piece };
  if (x.file) x.file = await names.file(x.file);
  if (x.library) x.library = await names.file(x.library);
  for (const key of ['ops', 'edits', 'resets']) {
    const other = typeof x[key] === 'string' && x[key].endsWith('.json') ? path.resolve(folder, x[key]) : null;
    if (other) x[key] = readJson(other);
    if (x[key] && key !== 'resets') x[key] = beside(x[key], other ? path.dirname(other) : folder);
  }
  if (x.do === 'reset') x.keep = keeping(x.keep);
  if (x.do === 'script' && typeof x.from === 'string') { x.code = fs.readFileSync(path.resolve(folder, x.from), 'utf8'); delete x.from; }
  if (x.pieces) x.pieces = await Promise.all(x.pieces.map(y => tidyPiece(y, folder, names)));
  return x;
}

const written = (r, { json }) => {
  if (json) { say(JSON.stringify(r, null, 1)); return r.error ? exits[r.state] || 4 : 0; }
  const code = state(r);
  if (!r.error) { report(r.report); for (const f of r.files || []) if (f.report) report(f.report); say(seconds(r.seconds)); }
  return code;
};
const shown = (r, { json }, print) => { read(r); if (json) say(JSON.stringify(r, null, 1)); else print(r); return 0; };

/** One change of one layer. */
const edit = (what) => async (c, [file, layer, ...rest]) => {
  const id = await c.names.file(file), change = what(rest);
  return written(await c.ask({ cmd: 'edit', file: id, edits: [{ id: await c.names.layer(id, layer, c.page), ...change }], dry: c.dry, allow: c.allow }), c);
};
const inCopy = (kind, what) => async (c, [file, layer, ...rest]) => {
  const id = await c.names.file(file);
  return written(await c.ask({ cmd: kind, file: id, id: await c.names.layer(id, layer, c.page), ...what(rest), dry: c.dry, allow: c.allow }), c);
};
const reading = (what, print) => async (c, [file, name]) => shown(await c.ask({ cmd: 'read', do: what, file: await c.names.file(file), what: name, depth: c.depth && Number(c.depth) }), c, print);
const onServer = (what, given = () => ({})) => async (c, args) => {
  if (c.dry) { say('DRY RUN: nothing was asked to the server'); return 0; }
  const r = await c.ask({ cmd: 'server', do: what, file: await c.names.file(args[0]), ...(await given(c, args)) });
  if (c.json) say(JSON.stringify(r, null, 1)); else say(r.error ? `${r.state}: ${r.error}` : `${r.state} ${args.join(' ')}${r.bytes ? `: ${(r.bytes / 1e6).toFixed(1)} MB` : ''}`);
  return r.error ? exits[r.state] || 4 : 0;
};

function printTree({ layers }) {
  const line = (l, depth) => {
    const component = l.main ? ` MAIN ${l.main}${variant(l.variant)}` : l['copy-of'] ? ` = ${l['copy-of']}${variant(l.variant)}` : '';
    say(`${'  '.repeat(depth)}${l.type} "${l.name}" ${l.width}x${l.height}${l.hidden ? ' HIDDEN' : ''}${component}${l.text ? ` "${l.text.replaceAll('\n', ' / ')}"` : ''}${typeof l.inside === 'number' ? ` (${l.inside} inside)` : ''}  ${l.id}`);
    if (Array.isArray(l.inside)) l.inside.forEach(x => line(x, depth + 1));
  };
  layers.forEach(l => line(l, 0));
}

function printCheck(r) {
  say(`${r.state} ${r.file}: ${r.layers} layers, ${r.copies} copies; ${r.moved} layers out of place, ${r.resized} of another size`);
  const kinds = Object.groupBy(r.faults, x => `${x.kind === 'value' ? 'value of ' : ''}${x.attr}`);
  for (const [kind, faults] of Object.entries(kinds)) {
    say(`  ${kind}: ${faults.length}`);
    for (const x of faults.slice(0, 8)) say(`     ${x.page} > ${x.board || ''} > ${x.copy ? `${x.copy} > ` : ''}${x.name} (${x.id}): ${x.what}`);
    if (faults.length > 8) say(`     ... and ${faults.length - 8} more (--json)`);
  }
  say(`${r.faults.length} faults, ${seconds(r.seconds)}`);
}

const ofOne = c => c.from && known(c.from).name;

function printFaults({ faults, seconds: took }) {
  for (const x of faults) {
    say(`${x.ask || x.proposals ? 'ASK   ' : x.fix ? 'FIX   ' : 'PERSON'} ${x.id}  ${x.file} > ${x.layer}: ${x.problem}${x.fix ? `. ${x.fix}` : ''}`);
    for (const y of x.proposals ?? []) say(`         ${y.id}  ${y.why ? `cannot be done: ${y.why}` : y.fix}`);
  }
  const ask = faults.filter(x => x.ask || x.proposals).length, sure = faults.filter(x => x.fix && !x.ask).length;
  say(`${faults.length} faults: ${sure} with one right answer, that \`penpot-cli fix\` writes; ${ask} with a fix that is only proposed, that it writes if you name it (\`fix --only <id>\`); ${faults.length - sure - ask} for a person; ${seconds(took)}`);
}

/** The files that could not be looked at: without them the answer is not the whole one. */
function notLookedAt(failed, names) {
  if (!failed?.length) return 0;
  console.error(`${failed.length} ${failed.length === 1 ? 'file' : 'files'} could not be looked at, so this is not all:\n${failed.map(x => `  ${names?.[x.file] ?? x.file}: ${x.why}`).join('\n')}`);
  return part;
}

/** What looks different since a version, file by file. A board that is in only one of both has only one picture. */
function printDifferences(r, out) {
  for (const f of r.files) {
    say(`${f.file}: ${f.changed.length} of ${f.boards} boards look different since "${f.since.label || f.since.id}" (${f.since.at})`);
    for (const b of f.changed) {
      const how = b.pixels ? `${b.pixels} pixels, ${(b.share * 100).toPrecision(2)} %, by ${b.most} of 255 at most, in ${b.box[2]}x${b.box[3]} at ${b.box[0]},${b.box[1]}` : '';
      say(`  ${b.is.padEnd(7)} ${b.page} > ${b.name} (${b.id})${how && `: ${how}`}${b.incomplete ? '  INCOMPLETE: it has a kind of drawing that is not painted, and it is another one' : ''}`);
      for (const x of (b.layers ?? []).slice(0, 5)) say(`          ${x.name} (${x.id}): ${x.what.join(', ')}`);
      if (b.layers?.length > 5) say(`          ... and ${b.layers.length - 5} layers more (--json)`);
      for (const x of [b.before, b.after]) if (x) say(`          ${x}`);
    }
  }
  say(`${r.changed} different, ${r.equal} equal (${r.boards - r.painted} of them not painted: nothing that is seen changed in them), ${seconds(r.seconds)}${r.changed ? `. The pictures are in ${out}` : ''}`);
}

/** The end of a job: its state, its pieces and how its files look now. */
function said(r, c, request) {
  if (c.json) { say(JSON.stringify(r, null, 1)); return r.error ? exits[r.state] || 4 : r['left-out'] ? part : 0; }
  const code = state(r.pieces?.some(x => x.problems) ? { ...r, problems: undefined } : r);
  pieces(r.pieces);
  looks(r.verify, r.state);
  for (const x of r.reports || []) report(x);
  if (r.error && r.job && request.cmd !== 'undo' && request.cmd) say(`\`penpot-cli resume ${r.job} --fix fix.json\` or \`--without "piece"\` runs it again with only that changed`);
  if (r['left-out']) say(`${r.state === 'DRY RUN' ? 'NOT ALL OF IT WOULD BE WRITTEN' : 'NOT ALL OF IT WAS WRITTEN'}: ${r['left-out']}`);
  if (r.seconds) say(seconds(r.seconds));
  return code || (r['left-out'] ? part : 0);
}
const job = async (c, request) => said(await c.ask({ ...request, dry: c.dry, independent: c.independent }), c, request);
const independent = { independent: ['', 'saves the pieces that do not need the ones that fail, instead of nothing; exit code 6 if some are left out'] };

const everyone = async (c, file) => (file ? { file: await c.names.file(file) } : { project: c.project });
const needsOne = (c, file) => { if (!file && !c.all) throw new Refusal('say a file, or --all with or without --project'); };

export const groups = {
  'The server': {
    login: {
      args: '<server>', summary: 'says who you are, once for each computer', options: { token: ['', 'with an access token instead of a password'], email: ['address', 'without asking; the password comes in the standard input'] },
      async run(c, [server]) { await c.stop(); const { url, name, note } = await accounts.login(server, c); say(`${name ?? 'you'} in ${url}`); if (note) say(`NOTE: ${note}`); return 0; }, alone: true,
    },
    logout: { args: '', summary: 'forgets it', alone: true, async run(c) { await c.stop(); say(`forgotten: ${accounts.logout(c.server).url}`); return 0; } },
    start: {
      args: '[file...]', summary: 'gets files ready, so that the first command is as fast as the others',
      async run(c, files) { return shown(await c.ask({ cmd: 'warm', files: await Promise.all(files.map(f => c.names.file(f))) }), c, r => { table(r.warm.map(x => [x.name, seconds(x.seconds)])); say(`ready, ${r.memory} MB`); }); },
    },
    extension: extensionCommand(() => Object.keys(commands)),
    stop: { args: '', summary: 'ends the program that stays in memory', alone: true, folder: true, async run(c) { say(await c.stop() ? 'stopped' : 'it was not running'); return 0; } },
  },
  'Looking': {
    files: { args: '[words]', summary: 'the files, with their team and project', folder: true, async run(c, [words]) {
      if (c.design) { const files = inFolder(c.design).filter(f => !words || f.name.toLowerCase().includes(words.toLowerCase())); if (c.json) say(JSON.stringify({ files }, null, 1)); else (files.length ? table : () => say('no files'))(files.map(f => [f.id, f.name])); return 0; }
      return shown(await c.ask({ cmd: 'files', words }), c, r => (r.files.length ? table : () => say('no files'))(r.files.map(f => [f.id, `${f.team}/${f.project}/${f.name}`, f.library ? 'library' : '']))); } },
    find: {
      args: '<file> <words>', summary: 'layers with those words in their name or their text', folder: true,
      async run(c, [file, what]) { return shown(await c.ask({ cmd: 'find', file: await c.names.file(file), what }), c, r => { for (const l of r.layers) say(`${l.id}  ${l.type.padEnd(5)} ${l.hidden ? 'HIDDEN ' : ''}${l.page} > ${l.board} > ... ${l.in} > ${l.name}${l.text ? ` "${l.text}"` : ''}`); say(r.layers.length === 200 ? '200 layers and there are more: use a longer word' : `${r.layers.length} layers`); }); },
    },
    tree: { args: '<file> [page or layer]', summary: 'the layers one inside the other', options: { depth: ['levels', '3 if it is not said'] }, folder: true, run: reading('tree', printTree) },
    layer: { args: '<file> <layer>', summary: 'everything that Penpot keeps of a layer', folder: true, async run(c, args) { return reading('layer', r => say(JSON.stringify(r.layers, null, 1)))(c, args); } },
    components: { args: '<file> [words]', summary: 'the components, their variants and how many copies the file has', folder: true, run: reading('components', r => table(r.components.map(x => [x.id, `${x.name}${variant(x.variant)}`, `${x.copies} copies`, x.library ? `in ${x.library}` : '']))) },
    tokens: { args: '<file> [words]', summary: 'the tokens, with their value now, and the themes', folder: true, run: reading('tokens', r => { table(r.tokens.map(t => [t.set, t.name, t.type, typeof t.value === 'string' ? t.value : JSON.stringify(t.value), t.now !== undefined && String(t.now) !== String(t.value) ? `= ${t.now}` : ''])); for (const t of r.themes) say(`theme ${t.name}: ${t.sets.join(', ')}`); }) },
    check: {
      args: '<file>', summary: 'is every copy like its component, and every layer in its place? Exit code 5 if not', folder: true,
      async run(c, [file]) { const r = read(await c.ask({ cmd: 'verify', file: await c.names.file(file) })); if (c.json) say(JSON.stringify(r, null, 1)); else printCheck(r); return r.state === 'RIGHT' ? 0 : 5; },
    },
    status: {
      args: '[file]', summary: 'which files have not taken yet what their libraries have new. Exit code 5 if any', options: { all: ['', 'every file'], project: ['name', 'only of that project'] },
      async run(c, [file]) {
        needsOne(c, file);
        const r = read(await c.ask({ cmd: 'status', ...await everyone(c, file) }));
        if (c.json) say(JSON.stringify(r, null, 1));
        else {
          const behind = r.files.filter(f => f.behind.length || f.tokens);
          for (const f of behind) say(`BEHIND ${f.project ? `${f.project}/` : ''}${f.name}: ${[f.behind.length && `new in ${f.behind.join(', ')}`, f.tokens && `${f.tokens} layers with an old value of their token`].filter(Boolean).join('; ')}`);
          say(`${r.state}: ${r.files.length} files, ${behind.length} behind`);
        }
        return r.state === 'BEHIND' ? 5 : 0;
      },
    },
    picture: {
      args: '<file> <board...>', summary: 'boards as PNG: by name, by id, or all of a page with "page:Name"', folder: true, min: 1,
      options: {
        out: ['folder', 'this one if it is not said'], theme: ['names', 'as if those themes were on, a picture for each: "Mode/Light,Mode/Dark"'], scale: ['number', '1 if it is not said'],
        language: ['code', 'with the words of that language, as "es", that an extension gives, and laid out again with them. Nothing is saved'],
        around: ['points', 'with that space at each side, where shadows are seen'], back: ['color', 'the colour of that space: #ffffff'], 'only-board': ['', 'without the shadow of the board, so that the picture is as big as it'],
        'whole-pixels': ['', 'every layer begins and ends in a whole pixel, as on a screen'], layers: ['', 'and a JSON beside each picture with the box of each layer'], boards: ['boards.json', 'boards that are in no file, painted with the tokens of this one'],
      },
      async run(c, [file, ...what]) {
        if (!what.length && !c.boards) throw new Refusal('say which boards: a name, an id or "page:Name"');
        if (c.language && (c.design || c.boards)) throw new Refusal(`--language reads the file from the server, so it does not go with ${c.design ? '--design' : '--boards'}`);
        const out = path.resolve(c.out || '.'), id = await c.names.file(file);
        const says = c.language && await textsIn(c, await loadAll(), id, c.language);
        fs.mkdirSync(out, { recursive: true });
        const asked = { cmd: 'picture', file: id, what, ...(says && { says, language: c.language }), out: slashes(out), scale: Number(c.scale || 1), themes: c.theme ? list(c.theme) : ['as-is'], 'only-board': c['only-board'], whole: c['whole-pixels'], layers: c.layers, ...(c.boards && { boards: slashes(c.boards) }), ...(c.around && { around: Number(c.around), back: c.back }) };
        return shown(await c.ask(asked), c, r => {
          for (const x of r.pictures) say(`${x.path}${x.incomplete ? '  INCOMPLETE: it has a kind of drawing that is not painted' : ''}`);
          for (const [theme, tokens] of Object.entries(r.unknown || {})) for (const [name, why] of Object.entries(tokens)) say(`  WARNING ${theme}: the token ${name} has no value there: ${why.slice(0, 160)}`);
          for (const line of about(r, c.language)) say(line);
          say(`${r.pictures.length} pictures, ${seconds(r.seconds)}`);
        });
      },
    },
    diff: {
      args: '<file...>', summary: 'the boards that look different since a version, with a picture of before and after of each one. Exit code 5 if any', min: 1,
      options: { from: ['version', 'its name, its id, or "last": before the last write of this program'], out: ['folder', '`penpot-diff` if it is not said'], scale: ['number', 'of the pictures; 1 if it is not said'] },
      async run(c, files) {
        if (!c.from) throw new Refusal('say since when: --from "name of a version". `penpot-cli versions <file>` says the ones that there are');
        const ids = await c.names.files(files), out = path.resolve(c.out || 'penpot-diff'), names = Object.fromEntries(ids.map((id, i) => [id, files[i]]));
        const r = read(await c.ask({ cmd: 'diff', files: ids, from: c.from, names, out: slashes(out), scale: Number(c.scale || 1) }));
        if (c.json) say(JSON.stringify(r, null, 1));
        else printDifferences(r, out);
        return notLookedAt(r.failed, names) || (r.changed ? 5 : 0);
      },
    },
  },
  'Mending': {
    fixes: {
      args: '[file...]', summary: 'the faults of the design, each with its id and, if there is one right answer, its fix; ASK if it is only proposed. Exit code 5 if any', folder: true,
      options: { from: ['extension', 'only the faults of its rules'], out: ['folder', 'leaves there `faults.json` and a picture of before and after for each fix'], theme: ['names', 'the themes of those pictures'], scale: ['number', '2 if it is not said'] },
      async run(c, files) {
        const ids = await c.names.files(files);
        if (!ids.length) throw new Refusal('say a file');
        const out = c.out && path.resolve(c.out);
        if (out) fs.mkdirSync(out, { recursive: true });
        const names = c.design && Object.fromEntries(inFolder(c.design).map(f => [f.id, f.name]));
        const r = read(await c.ask({ cmd: 'fixes', files: ids, from: ofOne(c), more: await faultsOf(c, await loadAll(), ids), names, out: out && slashes(out), themes: c.theme ? list(c.theme) : ['as-is'], scale: Number(c.scale || 2) }));
        r.faults = r.faults.map(x => Object.fromEntries(['id', 'file', 'page', 'layer', 'layer-id', 'problem', 'fix', 'ask', 'proposals', 'from', 'why', 'before', 'after'].filter(k => k in x).map(k => [k, x[k]])));
        if (out) fs.writeFileSync(path.join(out, 'faults.json'), `${JSON.stringify(r.faults, null, 1)}\n`);
        if (c.json) say(JSON.stringify(r, null, 1));
        else {
          printFaults(r);
          if (out) say(path.join(out, 'faults.json'));
        }
        return notLookedAt(r.failed, names) || (r.faults.length ? 5 : 0);
      },
    },
    fix: {
      args: '[file...]', summary: 'looks for the faults again and writes the sure fixes, all of them or none. Those marked ASK wait for --only', writes: true,
      options: { design: ['folder', 'the files of that folder; if one has changed on the server since, nothing is written'], from: ['extension', 'only the faults of its rules'], only: ['ids', 'only those, as `fixes` calls them. The way to write the ones marked ASK'] },
      async run(c, files) {
        const ids = await c.names.files(files);
        if (!ids.length) throw new Refusal('say a file, or --design with a folder');
        const r = await c.ask({ cmd: 'fix', files: ids, from: ofOne(c), more: await faultsOf(c, await loadAll(), ids), names: c.design && Object.fromEntries(inFolder(c.design).map(f => [f.id, f.name])), design: c.design, only: c.only === undefined ? undefined : list(c.only), dry: c.dry });
        if (!c.json) {
          for (const x of r.fixed || []) say(`  ${x.id}  ${x.file} > ${x.layer}: ${x.problem}. ${x.fix}`);
          if (r.left?.length) say(`${r.left.length} fixes left for you to choose: ${r.left.slice(0, 10).map(x => x.id).join(', ')}${r.left.length > 10 ? ', ... (--json)' : ''}. \`penpot-cli fix --only <id>\` writes the ones you want`);
        }
        return said(r, c, {});
      },
    },
  },
  'Changing': {
    text: { args: '<file> <layer> <words>', summary: 'the words of a text', writes: true, run: edit(([text]) => ({ text })) },
    hide: { args: '<file> <layer>', summary: 'hides a layer', writes: true, run: edit(() => ({ hidden: true })) },
    show: { args: '<file> <layer>', summary: 'shows it', writes: true, run: edit(() => ({ hidden: false })) },
    size: {
      args: '<file> <layer> <size>', summary: 'the size of a board or a rectangle: 360x48, 360x or x48', writes: true,
      run: edit(([size]) => { const m = /^(\d+(?:\.\d+)?)?x(\d+(?:\.\d+)?)?$/.exec(size); if (!m || size === 'x') throw new Refusal(`"${size}" is not a size: 360x48, 360x or x48`); return { ...(m[1] && { width: Number(m[1]) }), ...(m[2] && { height: Number(m[2]) }) }; }),
    },
    token: { args: '<file> <layer> <token> <attributes>', summary: 'a token and its value in those attributes: fill, row-gap,p1', writes: true, run: edit(([token, attributes]) => ({ tokens: { [token]: list(attributes) } })) },
    switch: { args: '<file> <copy> <properties>', summary: 'another variant in the same place: State=Hover,Size=Large', writes: true, run: inCopy('switch', ([values]) => ({ values: pairs(values) })) },
    swap: { args: '<file> <copy> <component> [properties]', summary: 'another component in the same place', writes: true, run: inCopy('swap', ([component, values]) => ({ component, values: pairs(values) })) },
    reset: {
      args: '<file> <copy...>', summary: 'a copy goes back to the look of its component and keeps its content. "odd": the ones that `check` finds', writes: true, options: { keep: ['kinds', 'only those of text, name and hidden stay as a person left them; "none", nothing does'] },
      async run(c, [file, ...copies]) {
        const id = await c.names.file(file), resets = copies[0] === 'odd' ? 'odd' : await Promise.all(copies.map(x => c.names.layer(id, x, c.page)));
        return written(await c.ask({ cmd: 'reset', file: id, resets, keep: keeping(c.keep), dry: c.dry, allow: c.allow }), c);
      },
    },
    do: {
      args: '<file> <operations.json>', summary: 'a list of operations, one after the other, as one write. See docs/operations.md', writes: true,
      async run(c, [file, from]) { const r = await c.ask({ cmd: 'ops', file: await c.names.file(file), ops: guarded(await loadAll(), operations(from)), dry: c.dry, allow: c.allow }); if (!c.json && !r.error) table(Object.entries(r.names || {})); return written(r, c); },
    },
    script: {
      args: '<file> <code.js>', summary: 'JavaScript inside the page of Penpot, with its `penpot` of the plugins. See docs/operations.md', writes: true,
      async run(c, [file, from]) {
        const r = await c.ask({ cmd: 'script', file: await c.names.file(file), code: fs.readFileSync(path.resolve(from), 'utf8'), dry: c.dry, allow: c.allow });
        if (!c.json && !r.error && r.returned !== undefined && r.returned !== null) say(typeof r.returned === 'string' ? r.returned : JSON.stringify(r.returned, null, 1));
        return written(r, c);
      },
    },
    mend: { args: '<file> [page]', summary: 'lays out again what `check` finds out of place', writes: true, async run(c, [file, page]) { return written(await c.ask({ cmd: 'mend', file: await c.names.file(file), pages: page ? [page] : [], dry: c.dry, allow: c.allow }), c); } },
    themes: { args: '<file> <theme...>', summary: 'turns on exactly those themes: "Mode/Light" "Brand/Blue"', writes: true, async run(c, [file, ...themes]) { return written(await c.ask({ cmd: 'themes', file: await c.names.file(file), themes, dry: c.dry, allow: c.allow }), c); } },
    update: {
      args: '[file]', summary: 'takes what the libraries have new', writes: true, options: { from: ['library', 'only that one'], all: ['', 'every file that is behind, as one write'], project: ['name', 'only of that project'], ...independent },
      async run(c, [file]) {
        needsOne(c, file);
        if (file && c.independent) throw new Refusal('--independent is for --all: one file is one piece');
        if (file && c.from) return written(await c.ask({ cmd: 'accept', file: await c.names.file(file), library: await c.names.file(c.from), dry: c.dry, allow: c.allow }), c);
        const what = await everyone(c, file); return file ? written(await c.ask({ cmd: 'update', ...what, dry: c.dry, allow: c.allow }), c) : job(c, { cmd: 'update', ...what }); },
    },
  },
  'Many changes as one': {
    run: {
      args: '<job.json>', summary: 'pieces of several files: all of it is saved, or nothing. See docs/jobs.md', writes: true, options: independent,
      async run(c, [from]) { const j = readJson(from), folder = path.dirname(path.resolve(from)), extensions = await loadAll(); return job(c, { cmd: 'run', request: { ...j, allow: [...(j.allow || []), ...c.allow], pieces: await Promise.all((j.pieces || []).map(async x => guardedPiece(extensions, await tidyPiece(x, folder, c.names)))) } }); },
    },
    resume: {
      args: '<job>', summary: 'runs a job again with only some pieces changed', writes: true, options: { fix: ['fix.json', 'what changes: {"piece": {"ops": {"3": {...}}}}'], without: ['pieces', 'the ones to leave out'], ...independent },
      async run(c, [id]) {
        const folder = c.fix && path.dirname(path.resolve(c.fix));
        const fix = c.fix && Object.fromEntries(await Promise.all(Object.entries(readJson(c.fix)).map(async ([k, v]) => [k, await tidyPiece(v, folder, c.names)])));
        return job(c, { cmd: 'resume', job: id, fix, without: list(c.without) });
      },
    },
    undo: { args: '[job]', summary: 'puts back what a job or a command wrote, in all its files; the last one if it is not said', writes: true, async run(c, [id]) { return job(c, { cmd: 'undo', job: id, marks: marksOfAll(await loadAll()) }); } },
    history: {
      args: '[job]', summary: 'what was written, and how each piece of a job ended', options: { last: ['number', '20 if it is not said'] },
      async run(c, [id]) {
        if (!id) return shown(await c.ask({ cmd: 'jobs', last: Number(c.last || 20) }), c, r => table(r.jobs.map(x => [x.id, x.undone ? `UNDONE by ${x.undone}` : x.state, x.pieces ? `${x.pieces} pieces${x.bad ? `, ${x.bad} bad` : ''}` : '', `${x.files.join(', ')}${x.why ? `  ${x.why.slice(0, 160)}` : ''}`])));
        return shown(await c.ask({ cmd: 'job', job: id }), c, ({ record: x }) => { say(`${x.id} "${x.name}": ${x.undone ? `UNDONE by ${x.undone}` : x.state}, ${x.at}${x.why ? `\n  ${x.why}` : ''}`); pieces(x.pieces); looks(x.verify); for (const f of x.files || []) say(`  ${f.state.padEnd(9)} ${f.name}: ${f.layers} layers, version of before ${f.version || '-'}`); });
      },
    },
  },
  'Files': {
    create: { args: '<project> <name>', summary: 'a new file', options: { 'new-project': ['', 'and the project, if there is none with that name'] }, async run(c, [project, name]) { if (c.dry) { say('DRY RUN: nothing was asked to the server'); return 0; } const r = read(await c.ask({ cmd: 'server', do: 'new-file', project, name, new: c['new-project'] })); if (c.json) say(JSON.stringify(r, null, 1)); else say(`${r.state} ${project}/${name}: ${r.id}`); return 0; } },
    rename: { args: '<file> <name>', summary: 'another name for a file', run: onServer('rename-file', (_, [, name]) => ({ name })) },
    publish: { args: '<file>', summary: 'other files can use it as a library', run: onServer('publish', () => ({ on: true })) },
    unpublish: { args: '<file>', summary: 'and not any more', run: onServer('publish', () => ({ on: false })) },
    link: { args: '<file> <library>', summary: 'the file uses that library', run: onServer('link', async (c, [, library]) => ({ library: await c.names.file(library) })) },
    unlink: { args: '<file> <library>', summary: 'and not any more', run: onServer('unlink', async (c, [, library]) => ({ library: await c.names.file(library) })) },
    export: { args: '<file> <out.penpot>', summary: 'the file in the format of Penpot', options: { libraries: ['', 'with its libraries'] }, run: onServer('export', (c, [, out]) => ({ out: slashes(out), libraries: Boolean(c.libraries) })) },
    tag: {
      args: '<name> [file...]', summary: 'a version with that name in several files: in all of them or in none. A name that one of them has is refused', writes: true, options: { design: ['folder', 'the files of that folder'] },
      async run(c, [name, ...files]) {
        const ids = await c.names.files(files);
        if (!ids.length) throw new Refusal('say the files, or --design with a folder');
        const r = await c.ask({ cmd: 'tag', name, files: ids, dry: c.dry });
        if (c.json) say(JSON.stringify(r, null, 1));
        else if (r.error) return state(r);
        else say(r.state === 'DRY RUN' ? `DRY RUN: "${name}" can be saved in ${r.files.join(', ')}` : `SAVED "${name}" in ${r.tagged.map(x => x.name).join(', ')}`);
        return r.error ? exits[r.state] || 4 : 0;
      },
    },
    fonts: { args: '<folder>', summary: 'brings to a folder with a design the fonts of its files, for its pictures without the server', async run(c, [folder]) { return shown(await c.ask({ cmd: 'fonts', design: slashes(folder) }), c, r => say(`${r.fonts} fonts, ${r.new} new`)); } },
    save: { args: '<file> <name>', summary: 'a version of the file as it is now', run: onServer('version', (_, [, name]) => ({ name })) },
    versions: { args: '<file>', summary: 'its versions', async run(c, [file]) { return shown(await c.ask({ cmd: 'versions', file: await c.names.file(file) }), c, r => table(r.versions.map(v => [v.id, v.at, `revn ${v.revn}`, v.label || '(automatic)']))); } },
    restore: { args: '<file> <version>', summary: 'goes back to a version, by its id or "last"', writes: true, async run(c, [file, version]) { if (c.dry) { say('DRY RUN: nothing was restored'); return 0; } const r = await c.ask({ cmd: 'restore', file: await c.names.file(file), version }); if (c.json) { say(JSON.stringify(r, null, 1)); return r.error ? exits[r.state] || 4 : 0; } if (r.error) return state(r); say(`${r.state} ${r.file}: it is as in the version "${r.label}"`); return 0; } },
  },
};

export const commands = Object.assign({}, ...Object.values(groups));