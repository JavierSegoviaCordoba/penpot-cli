// The commands of Penpot's server that this program asks for: their parameters and their answers are there.
import { compare } from './compare.mjs';

export const commands = 'backend/src/app/rpc/commands/';

const calls = [/\((?:server\/)?(?:rpc|post|post-text|long-rpc|upload)\s+"([a-z-]+)"/g, /\bcommand\(url, '([a-z-]+)'/g];
/** The names of the commands in a source of ours: (server/rpc "get-file" ...), or command(url, 'get-profile', ...). */
export const asked = text => [...new Set(calls.flatMap(call => [...text.matchAll(call)].map(m => m[1])))];

export function server(before, after, sources) {
  const places = new Map(before.files(commands).flatMap(file => [...before.named(file).keys()].filter(name => name.startsWith('::')).map(name => [name, file])));
  return sources.flatMap(([ours, text]) => asked(text).flatMap(command => {
    const name = `::${command}`, file = places.get(name);
    if (!file) return [{ kind: 'unknown', name, file: commands, ours }];
    const schemas = (before.named(file).get(name).match(/\bschema:[\w-]+/g) ?? []).filter(schema => before.named(file).has(schema));
    return compare(before, after, file, [name, ...new Set(schemas)]).map(x => ({ ...x, ours }));
  }));
}
