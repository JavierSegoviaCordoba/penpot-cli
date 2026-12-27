// The deps.edn of Penpot have commits with a few digits, and git only gives a whole one.

/** `found`: name -> commit of a repository. The whole commit of { version, tag }, or null when no tag and no branch is that one. */
export function wholeCommit(found, { version, tag }) {
  if (/^[0-9a-f]{40}$/.test(version)) return version;
  const all = [found.get(tag), ...found.values()].filter(commit => commit?.startsWith(version));
  return new Set(all).size === 1 ? all[0] : null;
}
