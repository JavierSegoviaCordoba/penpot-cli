// How the proofs are run and counted.
import assert from 'node:assert/strict';

let wrong = 0, done = 0;
/** ONLY="some words": the first proof, that makes the project, and the ones with those words in their name. */
const only = process.env.ONLY; let first = true;
export async function proof(name, work) {
  if (only && !first && !name.includes(only)) return; first = false;
  const start = Date.now();
  try { await work(); done += 1; console.log(`ok     ${name} (${((Date.now() - start) / 1000).toFixed(1)} s)`); } catch (error) { wrong += 1; console.log(`WRONG  ${name}\n${error.message}`); }
}

/** What came out, and the exit code of all of them. */
export function finish() {
  console.log(`${done} right, ${wrong} wrong`);
  process.exitCode = wrong ? 1 : 0;
}

export const near = (value, expected) => assert.ok(Math.abs(value - expected) < 0.001, `${value} is not ${expected}`);
