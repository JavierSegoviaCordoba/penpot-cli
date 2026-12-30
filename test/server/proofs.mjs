// How the proofs are run and counted.
import assert from 'node:assert/strict';

let wrong = 0, done = 0, left = 0;
/** A proof that cannot be tried here says why, and does not count as right. */
export class NotTried extends Error {}
/** ONLY="some words|other words": the first proof, that makes the project, and the ones with any of those words in their name: name also the ones that they need. */
const only = process.env.ONLY?.split('|'); let first = true;
export async function proof(name, work) {
  if (only && !first && !only.some(words => name.includes(words))) return; first = false;
  const start = Date.now();
  try { await work(); done += 1; console.log(`ok     ${name} (${((Date.now() - start) / 1000).toFixed(1)} s)`); } catch (error) { if (error instanceof NotTried) { left += 1; console.log(`NOT TRIED  ${name}: ${error.message}`); return; } wrong += 1; console.log(`WRONG  ${name}\n${error.message}`); }
}

/** What came out, and the exit code of all of them. */
export function finish() {
  console.log(`${done} right, ${wrong} wrong${left ? `, ${left} not tried` : ''}`);
  process.exitCode = wrong ? 1 : 0;
}

export const near = (value, expected) => assert.ok(Math.abs(value - expected) < 0.001, `${value} is not ${expected}`);
