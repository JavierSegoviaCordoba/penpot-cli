// Writes how the checks ended in the page of the run, and gives it to the next jobs as `summary` and `verdict`. Without a workflow, it prints it.
//
//   node scripts/ci/summary.mjs <title> <name of a check...>
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import { markdown, verdict } from './markdown.mjs';
import { kept } from './results.mjs';

const [title, ...names] = process.argv.slice(2), results = kept(names), text = markdown(title, results);
const { GITHUB_STEP_SUMMARY: page, GITHUB_OUTPUT: output } = process.env;
if (page) fs.appendFileSync(page, `${text}\n\n`);
else console.log(text);
if (output) {
  const end = randomUUID();
  fs.appendFileSync(output, `verdict=${verdict(results)}\nsummary<<${end}\n${text}\n${end}\n`);
}
