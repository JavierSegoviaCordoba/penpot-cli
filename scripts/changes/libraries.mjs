// The versions of the libraries: the ones of this program (shadow-cljs.edn, package.json and pins.mjs) against the ones that Penpot says in its own files.
const edn = ['common/deps.edn', 'frontend/deps.edn', 'exporter/deps.edn'];
const npm = ['common/package.json', 'frontend/package.json', 'exporter/package.json'];
export const manifests = [...edn, ...npm];

const whole = name => (name.includes('/') ? name : `${name}/${name}`);
const repository = url => url.replace(/\.git$/, '').replace(/^.*github\.com\//, '');

/** `text` from the bracket after `key` to the one that closes it. */
function block(text, key) {
  const start = text.indexOf('{', text.indexOf(key));
  for (let i = start, depth = 0; i < text.length; i += 1) {
    if (text[i] === '{') depth += 1;
    else if (text[i] === '}') { depth -= 1; if (!depth) return text.slice(start + 1, i); }
  }
  return '';
}

/** library -> its version, or the commit of a git one, by the first `:deps` of a deps.edn. */
export function depsOf(text) {
  const found = new Map();
  for (const [, name, said] of block(text.replace(/;[^\n]*/g, ''), ':deps').matchAll(/([\w.\/-]+)\s*\{([^{}]*)\}/g)) {
    const [version, sha, url, tag] = [':mvn/version', ':git/sha', ':git/url', ':git/tag'].map(key => new RegExp(`${key}\\s*"([^"]+)"`).exec(said)?.[1]);
    if (version) found.set(whole(name), { version });
    else if (sha) found.set(repository(url ?? ''), { version: sha, tag });
  }
  return found;
}

/** package -> what a package.json asks for. */
export function packagesOf(text) {
  const { dependencies, devDependencies } = JSON.parse(text);
  return new Map(Object.entries({ ...devDependencies, ...dependencies }).map(([name, version]) => [name, { version }]));
}

/** library -> version, of the `:dependencies` of shadow-cljs.edn. */
const pinned = text => new Map([...text.replace(/;[^\n]*/g, '').split(':dependencies')[1].split(':builds')[0].matchAll(/\[([\w.\/-]+)\s+"([^"]+)"\]/g)].map(([, name, version]) => [whole(name), version]));

/** Whether the version `ours` is one that Penpot asks for: the same one, or a later one of the same `^`. */
export function fits(ours, theirs) {
  const same = text => text.replace(/^github:/, '');
  if (same(ours) === same(theirs) || (/^[0-9a-f]{7,40}$/.test(theirs) && ours.startsWith(theirs))) return true;
  if (!/^\^\d+\.\d+\.\d+$/.test(theirs) || !/^\d+\.\d+\.\d+$/.test(ours)) return false;
  const [a, b] = [ours, theirs.slice(1)].map(version => version.split('.').map(Number)), first = b.findIndex(n => n > 0), at = a.findIndex((n, i) => n !== b[i]);
  return at < 0 || (at > first && a[at] > b[at]);
}

const merged = (tree, files, read) => new Map(files.flatMap(file => (tree.read(file) === null ? [] : [...read(tree.read(file))].map(([name, x]) => [name, { ...x, file }]))));

/**
 * `ours`: { edn, npm, git }: the text of shadow-cljs.edn, the one of package.json, and the libraries of pins.mjs. A `changed` one has in `wants` what
 * scripts/update.mjs writes.
 */
export function libraries(before, after, ours) {
  const mine = [
    [edn, depsOf, [...[...pinned(ours.edn)].map(([name, version]) => [name, version, 'shadow-cljs.edn']), ...ours.git.map(({ url, commit }) => [repository(url), commit, 'scripts/penpot/pins.mjs', url])]],
    [npm, packagesOf, Object.entries(JSON.parse(ours.npm).dependencies).filter(([, version]) => !version.startsWith('file:')).map(([name, version]) => [name, version, 'package.json'])],
  ];
  return mine.flatMap(([files, read, list]) => {
    const [old, now] = [merged(before, files, read), merged(after, files, read)], known = new Set(list.map(([name]) => name));
    const differ = list.flatMap(([name, version, file, url]) => {
      const [was, is] = [old.get(name), now.get(name)];
      if (!is) return was ? [{ kind: 'gone', name, file, note: 'Penpot does not use it any more' }] : [];
      if (fits(version, is.version)) return [];
      return [{ kind: 'changed', name, file, note: `${version} here`, now: is.tag ? `${is.version} (${is.tag})` : is.version, wants: { version: is.version, tag: is.tag }, url }];
    });
    const more = [...now].filter(([name]) => files === edn && !known.has(name) && !old.has(name)).map(([name, { version, file }]) => ({ kind: 'new', name, file, now: version, note: 'if the code that is taken needs it' }));
    return [...differ, ...more];
  });
}
