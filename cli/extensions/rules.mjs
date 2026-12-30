// The rules of the extensions: their faults come out in `fixes`, and `fix` writes them, together with the ones of penpot-cli.
import { contextOf } from './context.mjs';
import { guarded } from './data.mjs';
import { own } from './store.mjs';

const slug = text => String(text ?? '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '');

/**
 * A fault as the program takes it. `autoFix` is for what has one right answer and loses nothing; `proposals`, for a person to choose. What it is about, when
 * it is no layer, goes in its id.
 */
function asked(extension, rule, file, { layer = {}, about, problem, autoFix, proposals = [] }) {
  const fixOf = ({ label, ops }) => ({ fix: label, piece: { do: 'ops', file, ops: guarded([extension], ops) } });
  return {
    from: extension.name, kind: { type: 'rule', rule: rule.id }, base: [extension.name, rule.id, slug(about ?? layer.name)].filter(Boolean).join('-'),
    'file-id': file, page: layer.page ?? '', layer: layer.path ?? about ?? '', 'layer-id': layer.id ?? file, problem,
    ...(autoFix ? fixOf(autoFix) : proposals.length && { proposals: proposals.map(fixOf) }),
  };
}

/** `files`: their ids. A file where the extension has nothing (its `read` gives nothing) is not looked at. */
export async function faultsOf(c, extensions, files) {
  const out = [];
  for (const extension of extensions.filter(x => x.rules.length)) {
    const context = contextOf(c, extension);
    for (const id of files) {
      await own(extension, async () => {
        const read = await context.read(id);
        if (read) for (const rule of extension.rules) for (const x of rule.find(read)) out.push(asked(extension, rule, id, x));
      });
    }
  }
  return out;
}
