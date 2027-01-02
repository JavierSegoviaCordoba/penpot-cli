#!/usr/bin/env node
import path from 'node:path';
import { parseArgs } from 'node:util';
import { account } from './account.mjs';
import { commands, groups } from './commands.mjs';
import { option } from './engine.mjs';
import { commandsOf } from './extensions/commands.mjs';
import { installed } from './extensions/store.mjs';
import { inFolder, names } from './names.mjs';
import { done, envelope, failed } from './format/envelope.mjs';
import { writeOutcome } from './format/write.mjs';
import { Refusal, keep, say, table } from './print.mjs';
import { program } from './program.mjs';

const folder = { design: ['folder', 'reads the files of that folder, `files.json` and what it says, and asks nothing to a server. See docs/design-folder.md'] };
const common = { json: ['', 'the whole answer, for programs'], server: ['address', 'another one than the last of `login`'], help: ['', 'this'] };
const writing = { dry: ['', 'says what it would do and writes nothing'], allow: ['kinds', 'things that nobody asked for and may happen: texts, tokens, layers, order, components, names, hidden, sizes, outside, content, links; or only "layers:Name" and "content:Text"'], page: ['name', 'where to look for the layer, when several have its name'], ...option };

const optionsOf = command => ({ ...command.options, ...(command.writes && writing), ...(command.folder && folder), ...common });

function helpOf(name, command) {
  say(`penpot-cli ${name} ${command.args}`.trim());
  say(`\n${command.summary}\n`);
  table(Object.entries(optionsOf(command)).map(([key, [value, what]]) => [`  --${key}${value ? ` <${value}>` : ''}`, what]));
}

function helpOfExtension(name, { summary, commands: own }) {
  say(`penpot-cli ${name} <command> ...\n\n${summary}\n`);
  table(Object.entries(own).map(([key, { args, summary: what }]) => [`  ${key} ${args}`, what]));
  say(`\n\`penpot-cli ${name} <command> --help\` says its options.`);
}

function help() {
  say('Reads and changes Penpot files, with the same result as its page.\n\n  penpot-cli <command> "Project/File" ...');
  for (const [title, group] of Object.entries(groups)) { say(`\n${title}`); table(Object.entries(group).map(([key, { args, summary }]) => [`  ${key} ${args}`, summary])); }
  const extensions = installed();
  if (extensions.length) { say('\nExtensions'); table(extensions.map(x => [`  ${x.name} <command>`, x.summary])); }
  say('\n`penpot-cli <command> --help` says its options. Files and layers go by their name, "Project/File" and "Board > Row > Label", or by their id.');
  say('Exit codes: 0 done, 1 the command is not clear, 2 nothing written, 3 rolled back, 4 it could not be rolled back or it is not known how it ended, 5 `check` or `status` found something, 6 something is missing in what it says.');
}

/** With `--json` a command says one thing, its answer, also when it is not clear or when it fails. */
async function answered(asked, command, rest) {
  if (!rest.includes('--json') || rest.includes('--help')) return launch(asked, command, rest);
  const said = keep();
  let outcome, code;
  try { code = await launch(asked, command, rest, x => { outcome = x; }); } catch (error) {
    const clear = error instanceof Refusal, message = clear ? [error.message, ...error.lines].join('\n') : error.stack;
    const writes = command.writes || command.changes;
    outcome = writes ? writeOutcome({ state: clear ? 'NOTHING WRITTEN' : 'NOT KNOWN', error: message }) : failed(message);
    code = writes && !clear ? 4 : 1;
  }
  console.log(JSON.stringify(envelope(asked, outcome ?? done({ said }))));
  return code;
}

async function main([name, ...rest]) {
  if (!name || name === 'help' || name === '--help') { if (commands[rest[0]]) helpOf(rest[0], commands[rest[0]]); else help(); return 0; }
  if (commands[name]) return answered({ name }, commands[name], rest);
  const extension = await commandsOf(name), [own, ...more] = rest;
  if (!extension) throw new Refusal(`there is no command "${name}": \`penpot-cli --help\``);
  if (!own || own === 'help' || own === '--help') { helpOfExtension(name, extension); return 0; }
  if (!Object.hasOwn(extension.commands, own)) throw new Refusal(`"${name}" has no command "${own}": \`penpot-cli ${name} --help\``);
  return answered({ name: own, extension: name }, extension.commands[own], more);
}

async function launch(asked, command, rest, answer) {
  const name = asked.extension ? `${asked.extension} ${asked.name}` : asked.name;
  const options = { ...optionsOf(command), dry: writing.dry };
  let parsed;
  try {
    parsed = parseArgs({ args: rest, allowPositionals: true, options: Object.fromEntries(Object.entries(options).map(([key, [value, , many]]) => [key, { type: value ? 'string' : 'boolean', multiple: many === 'many' }])) });
  } catch (error) { throw new Refusal(`${error.message.split('. ')[0]}: \`penpot-cli ${name} --help\``); }
  const { values, positionals } = parsed;
  if (values.help) { helpOf(name, command); return 0; }
  const needed = command.min ?? (command.args.match(/<[^>]+>/g) || []).length, open = /\.\.\.[>\]]$/.test(command.args), most = (command.args.match(/<[^>]+>|\[[^\]]+\]/g) || []).length;
  if (positionals.length < needed || (positionals.length > most && !open)) throw new Refusal(`it is \`penpot-cli ${name} ${command.args}\``);

  const context = { ...values, answer, allow: (values.allow || '').split(',').map(x => x.trim()).filter(Boolean) };
  const design = values.design && path.resolve(values.design).replaceAll('\\', '/');
  if (command.alone) return command.run({ ...context, async stop() { try { return await program(design ? { design } : account(name === 'login' ? positionals[0] : values.server)).stop(); } catch { return false; } } }, positionals);
  if (design) inFolder(design);
  // What only reads needs neither the server nor an account; what writes does, and takes from the folder which files they are.
  const who = design && command.folder ? { design } : account(values.server), running = program({ ...who, engine: values.engine });
  if ((command.writes || command.changes) && !values.dry) await running.sameVersion();
  return command.run({ ...context, account: who, ask: running.ask, design, names: names(running.ask, design) }, positionals);
}

try {
  process.exitCode = await main(process.argv.slice(2));
} catch (error) {
  if (!(error instanceof Refusal)) throw error;
  console.error(error.message);
  for (const line of error.lines) console.error(line);
  process.exitCode = 1;
}
