// One job of `penpot-update`: some files that take the same libraries. What it lacks is brought, and then it is asked again.
import fs from 'node:fs';
import { bring, missing, ofTeam } from './fonts.mjs';
import { isMemory, noMemory } from './memory.mjs';
import { together } from './plan.mjs';

const rust = { name: 'rust' };
/** What its guard stops is nobody's lack: a page would stop it too. */
const refused = ({ refused: why, kind, problems }) => isMemory(why) ? { state: 'bad', why: noMemory, engine: rust } : ({ state: 'bad', why: why.replace(/^refused: /, ''), engine: kind === 'guard' ? rust : { ...rust, lacks: 'learn' }, ...(problems?.length && { problems }) });
const done = (x, libraries) => ({ state: 'good', did: { changes: x.changes, libraries }, engine: rust, asked: x.asked ?? {}, summary: x.summary, seconds: x.parts.reduce((all, [, ms]) => all + ms, 0) / 1000 });

function jobOf(group, { local, variants, allow, programs, fonts, answer }) {
  const [{ libraries, others }] = group, given = id => ({ library: local.now(id), ...(local.changed(id) && { libraryBefore: local.before.get(id) }) });
  const there = others.filter(id => local.before.has(id));
  return {
    libraries: libraries.map(given), others: there.map(local.now), sync: libraries.length > 0,
    // The big ones first: the others fit beside them. Only who uses a file needs to have it whole.
    files: group.map(({ id, isUsed }) => ({ file: local.before.get(id), ...(isUsed && { to: local.whole(`${id}.after.transit`) }), changes: local.whole(`${id}.changes.transit`) })),
    // What only moved by rounding is as it was: of tens of thousands of changes some tens are left.
    still: true, summary: true, allow, teamFonts: ofTeam(variants), fonts, renderer: programs.renderer, answer,
    ...together([...libraries, ...there].map(local.size)),
  };
}

/** How each file of a group ended, by its id. */
export async function work(group, tools, number) {
  const { local, programs, server, fonts } = tools, answer = local.whole(`answer-${number}.json`), file = local.whole(`job-${number}.json`);
  const write = files => { const job = jobOf(files, { ...tools, answer }); fs.writeFileSync(file, JSON.stringify(job)); };
  const needs = async () => { write(group); return programs.needs(file); };
  let needed = await needs();
  for (let lacks; (lacks = needed.libraries.filter(id => !local.gone.has(id) && !local.before.has(id))).length;) {
    await local.bring(lacks);
    // A library that is not linked any more, and whose copies are still there.
    for (const x of group) x.others = [...new Set([...x.others, ...lacks])];
    needed = await needs();
  }
  await bring(needed.fonts, fonts, server.asset);
  const ends = new Map();
  for (let todo = group; todo.length;) {
    write(todo);
    await programs.update(file);
    const { files } = JSON.parse(fs.readFileSync(answer, 'utf8')), again = [], asked = [];
    for (const [i, x] of files.entries()) {
      const one = todo[i], font = x.kind === 'missing' && missing(x.refused);
      if (font && !one.fonts.has(font.address)) { one.fonts.add(font.address); again.push(one); asked.push(font); } else ends.set(one.id, x.refused === undefined ? done(x, one.libraries.length) : refused(x));
    }
    // One that is not there either is said by the next try.
    await bring(asked, fonts, server.asset).catch(() => {});
    todo = again;
  }
  return ends;
}
