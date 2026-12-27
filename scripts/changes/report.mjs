// What is said to a person.
const line = ({ kind, name, file, now, note, ours }) => `  ${kind.padEnd(8)} ${name}${now ? ` -> ${now}` : ''}  ${file}${ours ? `\n${' '.repeat(11)}here: ${ours}` : ''}${note ? `\n${' '.repeat(11)}${note}` : ''}`;

export function report({ pinned, target, used = pinned.version, moved, sections, taken }) {
  const same = pinned.commit === target.commit, out = [];
  out.push(same ? `Penpot ${pinned.version} is the one that is used, and there is no newer release.` : `Penpot ${target.version} (${target.commit}); ${used === pinned.version ? 'here' : 'from'} ${pinned.version} (${pinned.commit}).`);
  if (moved) out.push(`The tag ${pinned.version} of Penpot is now another commit: ${moved}.`);
  for (const { title, todo, found } of sections.filter(section => section.found.length)) out.push('', `${title}: ${found.length}. ${todo[0].toUpperCase()}${todo.slice(1)}.`, ...found.map(line));
  if (!same) {
    out.push('', 'Files in what is taken whole:');
    for (const { path, files, changed, added, gone } of taken) out.push(`  ${path}  ${changed.length} changed, ${added.length} new, ${gone.length} gone, of ${files}`);
  }
  const quiet = sections.filter(section => !section.found.length).map(section => section.title.toLowerCase());
  if (quiet.length) out.push('', `Nothing to do in: ${quiet.join(', ')}.`);
  if (!same) out.push('', `${used === target.version ? 'What to do with each one' : 'How to go to that version'}: skills/penpot-update/SKILL.md. Nothing was changed here.`);
  return out.join('\n');
}
