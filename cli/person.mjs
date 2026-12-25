// What is asked to a person. A script is never asked: it gets a refusal that says what is missing.
import readline from 'node:readline';
import { Writable } from 'node:stream';

export const isPerson = () => Boolean(process.stdin.isTTY && process.stderr.isTTY);

export function askPerson(question, { hidden = false } = {}) {
  let quiet = false;
  const output = new Writable({ write(chunk, _encoding, done) { if (!quiet) process.stderr.write(chunk); done(); } });
  const rl = readline.createInterface({ input: process.stdin, output, terminal: true });
  return new Promise(resolve => {
    rl.question(question, answer => { rl.close(); if (hidden) process.stderr.write('\n'); resolve(answer.trim()); });
    quiet = hidden;
  });
}

export async function readAll(stream) {
  let text = '';
  for await (const chunk of stream.setEncoding('utf8')) text += chunk;
  return text;
}
