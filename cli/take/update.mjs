// `update` with the programs in Rust alone: this command asks the server for a few lists and starts them one after another. The program in memory, that has a page of
// Penpot inside, is not needed, nor its memory.
import path from 'node:path';
import { Lacking, programs as inRust } from './programs.mjs';
import { folderOf } from './folder.mjs';
import { history as historyIn } from './history.mjs';
import { leaveOut, workOut } from './levels.mjs';
import { Stopped, localFiles } from './local.mjs';
import { halfChanged } from './plan.mjs';
import { related } from './related.mjs';
import { saved } from './saving.mjs';
import { failure, pieceName, piecesOf } from './saying.mjs';
import { server as serverOf } from './server.mjs';
import { each } from './each.mjs';
import { Refusal } from '../print.mjs';

const nothing = 'NOTHING WRITTEN';

/** Every file that uses a library, of one project or of all of them. */
async function linked(files, project, server) {
  const there = files.filter(x => project === undefined || x.project === project);
  if (project !== undefined && !there.length) throw new Refusal(`there is no project "${project}" with files in it`);
  const links = await each(there, x => server.links(x.id));
  return there.filter((x, i) => links[i].some(y => !y.isIndirect)).map(x => x.id);
}

/** What is saved of what was worked out. */
function saveOf(ends, local) {
  const good = [...ends].filter(([, x]) => x.state === 'good'), changed = good.filter(([, x]) => x.did.changes);
  const kept = new Set(changed.map(([id]) => id));
  return {
    files: changed.map(([id, x]) => ({ id, before: local.before.get(id), changes: local.whole(`${id}.changes.transit`), asked: x.asked })),
    libraries: Object.fromEntries([...local.before].filter(([id]) => !kept.has(id))),
    taken: good.flatMap(([file, x]) => x.taken.map(library => ({ file, library, ...local.readAs(library) }))),
  };
}

/** `file`: its id, or nothing for all of them. `from`: the only library that it takes, also when it has nothing new. Gives what the program in memory says of the same command. */
export async function update({ file, from, project, dry = false, allow = [], independent = false }, { account, engine, say = text => console.error(`... ${text}`), server = serverOf(account), programs = inRust({ account, engine, say }) }) {
  const started = Date.now(), ask = `${process.pid}-${started}`, all = !file, name = all ? 'update all' : 'update';
  const history = historyIn(programs.history), { folder, drop } = folderOf('take');
  const seconds = () => (Date.now() - started) / 1000;
  let job, record = { name, ask };
  const fail = (error, more = {}) => {
    if (job) history.putRecord({ id: job, ...record, state: nothing, why: error, ...(more.pieces && { pieces: more.pieces }) });
    return { state: nothing, error, ...(job && { job }), ...more, seconds: seconds() };
  };
  try {
    await programs.check();
    const files = await server.files(), known = new Map(files.map(x => [x.id, x]));
    if (file && !known.has(file)) return fail(`there is no file ${file}`);
    const targets = file ? [file] : await linked(files, project, server);
    if (all) {
      const pieces = targets.map(id => ({ piece: pieceName(known.get(id)), do: 'update', file: id }));
      if (!dry) { job = history.newId(name); history.putRequest(job, { name, verify: false, allow, pieces }); }
      record = { ...record, job: true, tries: 1 };
      if (!pieces.length) return fail('the job has no pieces');
    }
    const its = await related(targets, known, server), local = localFiles({ programs, server, folder });
    const half = halfChanged([...its.links.keys()], history.records(), history.isKept);
    if (half) return fail(`"${half.name}" was left half changed by "${half.job}", that could not go back: \`penpot-cli undo ${half.job}\` first, or \`restore\` one of its versions`);
    if (from && !its.links.get(file).some(x => x.id === from && !x.isIndirect)) return fail(`"${known.get(file).name}" does not use that library`);
    const tools = { from: from && { file, library: from }, local, programs, server, known, allow, dry, say, records: history.records(), fonts: path.join(programs.cache, 'fonts') };
    const ends = await workOut(targets, its, tools), nameOf = id => known.get(id)?.name ?? id;
    const lacks = [...ends.values()].find(x => x.engine?.lacks)?.engine.lacks, isBad = x => x.state !== 'good';
    if (independent && !lacks) leaveOut(ends, its, nameOf);
    const pieces = piecesOf(targets, ends, known), bad = pieces.filter(isBad);
    const isLeft = all && independent && !lacks && bad.length < pieces.length;
    // Pieces without a job say that it was only tried.
    const tried = dry ? { pieces } : {};
    if (bad.length && !isLeft) return all ? fail(failure(pieces), { pieces, ...(lacks && { lacks }) }) : fail([...new Set(bad.filter(x => x.state === 'bad').map(x => x.why))].join('; '), { ...tried, problems: bad.flatMap(x => x.problems ?? []), ...(lacks && { lacks }) });
    const left = bad.length ? failure(pieces, true) : undefined, more = { pieces, ...(left && { 'left-out': left }) };
    const worked = seconds(), reports = [...ends.values()].filter(x => !isBad(x) && x.did.changes).map(x => x.summary);
    const end = await saved(programs, 'save', { what: name, dry, allow, record: { ...record, ...(job && { id: job }), ...more }, ...saveOf(ends, local) });
    if (end.error && end.state === nothing) { const { state: _, error, job: __, ...rest } = end; return fail(error, { ...rest, ...(all || dry ? more : {}) }); }
    if (job && end.state === 'NOTHING TO CHANGE') history.putRecord({ id: job, ...record, ...more, state: end.state });
    return { ...end, ...(all && !dry && { job }), ...more, reports, compute: worked, save: seconds() - worked, seconds: seconds() };
  } catch (error) {
    // Until something is sent every error ends here, and the save says its own.
    if (error instanceof Lacking) return fail(error.message, { lacks: error.lacks });
    if (error instanceof Stopped) return { ...fail(error.message, { ...(error.problems && { problems: error.problems }) }), state: error.state };
    if (error instanceof Refusal) return fail(error.message);
    throw error;
  } finally { drop(); }
}
