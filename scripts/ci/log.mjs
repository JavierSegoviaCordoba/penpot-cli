// What can be shown of a log: short, with no colours, and with nothing that looks like a key or says whose computer it is.
import os from 'node:os';

const secrets = [
  [/\b(gh[a-z]_|github_pat_)\w+/g, '***'],
  [/\b(authorization|cookie|set-cookie)\b\s*[:=].*/gi, '$1: ***'],
  [/\b(bearer|token)\s+[\w.~+/=-]{12,}/gi, '$1 ***'],
  [/\b([\w-]*(?:token|password|secret|session)[\w-]*)(["']?\s*[:=]\s*["']?)[^\s"',;]+/gi, '$1$2***'],
  [/(https?:\/\/)[^\s/@]+@/g, '$1***@'],
];

export function clean(text, home = os.homedir()) {
  const plain = text.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '').replace(/\r\n/g, '\n').replace(/^.*\r(?!\n)/gm, '');
  return secrets.reduce((said, [pattern, instead]) => said.replace(pattern, instead), plain).replaceAll(home, '~').trim();
}

const cut = (line, size = 300) => (line.length > size ? `${line.slice(0, size)}...` : line);

/** The last lines. */
export function tail(text, lines = 40) {
  const all = text.split('\n');
  return [...(all.length > lines ? [`... ${all.length - lines} lines before`] : []), ...all.slice(-lines).map(line => cut(line))].join('\n');
}

/** The first characters, up to the end of a line. */
export function head(text, size = 15_000) {
  if (text.length <= size) return text;
  return `${text.slice(0, text.lastIndexOf('\n', size))}\n... the rest is in the log`;
}

/** The names of what failed, as the tests of here say it: the proofs, node:test and cljs.test. */
export function faults(text, most = 20) {
  const found = [...new Set(text.split('\n').filter(line => /^\s*(WRONG  |✖ (?!failing tests)|not ok |FAIL in |ERROR in )/.test(line)).map(line => cut(line.trim().replace(/ \([\d.]+m?s\)$/, ''), 160)))];
  return found.length > most ? [...found.slice(0, most), `... and ${found.length - most} more`] : found;
}
