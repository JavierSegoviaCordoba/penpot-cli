// How much changed in the folders that are taken whole. Nothing is to be done for each file: it says how big the step is, and where.
export function taken(before, after, paths) {
  return paths.map(path => path.replace(/^\//, '')).map(path => {
    const [a, b] = [before.files(path), after.files(path)], [old, now] = [new Set(a), new Set(b)];
    return {
      path, files: b.length,
      changed: b.filter(file => old.has(file) && before.read(file) !== after.read(file)), added: b.filter(file => !old.has(file)), gone: a.filter(file => !now.has(file)),
    };
  });
}
