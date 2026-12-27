// Which versions of Penpot there are, from the answer of `git ls-remote`.

/** name -> commit, of the tags and the branches. An annotated tag has a second line, `^{}`, with the commit that it is about. */
export function refs(text) {
  const found = new Map();
  for (const line of text.split('\n')) {
    const [, commit, name, peeled] = /^([0-9a-f]{40})\s+refs\/(?:tags|heads)\/(.+?)(\^\{\})?$/.exec(line.trim()) ?? [];
    if (name && (peeled || !found.has(name))) found.set(name, commit);
  }
  return found;
}

const numbers = name => /^(\d+)\.(\d+)\.(\d+)$/.exec(name)?.slice(1).map(Number);

/** Below 0 when `a` is older. A release is only three numbers: 2.21.0-RC1 is not one. */
export function order(a, b) {
  const [x, y] = [numbers(a), numbers(b)];
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
}

export const newest = found => [...found.keys()].filter(numbers).sort(order).at(-1);

/**
 * The version to look at: the one of `asked`, a tag, a branch or a whole commit; without it, the newest release, or the pinned one when that is newer, as
 * a release candidate is.
 */
export function target(found, pinned, asked) {
  if (asked) {
    const commit = found.get(asked) ?? (/^[0-9a-f]{40}$/.test(asked) ? asked : null);
    if (!commit) throw new Error(`Penpot has no version "${asked}"`);
    return { version: asked, commit };
  }
  const version = newest(found);
  if (!version) throw new Error('Penpot has no release: its tags have other names now');
  const base = pinned.version.split('-')[0];
  if (numbers(base) && order(version, base) < 0) return { version: pinned.version, commit: pinned.commit };
  return { version, commit: found.get(version) };
}
