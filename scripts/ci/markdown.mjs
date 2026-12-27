// The checks of a workflow for a person: the page of the run and the comment of the pull request have the same text.
import { clean, faults, head, tail } from './log.mjs';

const states = {
  right: ['✅', 'right'], answer: ['👀', 'to read'], wrong: ['❌', 'fails'], late: ['⏱️', 'did not end in its time'], running: ['⏱️', 'was stopped'], missing: ['⚪', 'did not run'],
};
const good = ({ state }) => state === 'right' || state === 'answer';
const time = seconds => (seconds === undefined ? '' : seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`);

/** A block that nothing in the text can close. Inside it a name with @ calls nobody. */
function block(text) {
  const fence = '`'.repeat(Math.max(3, ...[...text.matchAll(/`+/g)].map(([marks]) => marks.length + 1)));
  return `${fence}text\n${text}\n${fence}`;
}
const folded = (title, text) => `<details><summary>${title}</summary>\n\n${block(text)}\n\n</details>`;

/** One line: whether there are failures, and which. */
export function verdict(results) {
  const bad = results.filter(result => !good(result)), read = results.filter(({ state }) => state === 'answer');
  if (bad.length) return `Failures in ${bad.length} of ${results.length}: ${bad.map(({ name }) => name).join(', ')}`;
  return `No failures${read.length ? `; to read before merging: ${read.map(({ name }) => name).join(', ')}` : ''}`;
}

/** `title`: what is checked. `most`: GitHub takes 65,536 characters in a comment, so a log that does not fit is only named. */
export function markdown(title, results, most = 40_000) {
  const said = results.map(result => ({ ...result, log: clean(result.log) })), bad = said.filter(result => !good(result)), logs = [];
  const rows = said.map(({ name, state, seconds }) => `| ${states[state][0]} | ${name} | ${states[state][1]} | ${time(seconds)} |`);
  const out = [`### ${bad.length ? '❌' : '✅'} ${title}`, `**${verdict(said)}**`, ['| | Check | | Time |', '|---|---|---|---|', ...rows].join('\n')];
  for (const { name, state, log, minutes } of bad.filter(({ state }) => state !== 'missing')) {
    const names = faults(log);
    if (state === 'late') out.push(`\`${name}\` was stopped after ${minutes} minutes.`);
    if (names.length) out.push(`What fails in \`${name}\`:`, block(names.join('\n')));
    logs.push([name, folded(`${name}: the end of its log`, tail(log))]);
  }
  for (const { name, state, log } of said.filter(good)) if (state === 'answer' || name === 'pins') logs.push([name, folded(`${name}: what it says`, head(log))]);
  for (const [name, text] of logs) out.push([...out, text].join('\n\n').length > most ? `What \`${name}\` says is too long for here: it is in the log.` : text);
  return out.join('\n\n');
}
