// A server and the programs in Rust that are not real, for `update`: they keep what they were asked, and each test says how they answer.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { update } from '../../cli/take/update.mjs';

export const idOf = n => `00000000-0000-0000-0000-${String(n).padStart(12, '0')}`;
export const numberOf = file => Number(path.basename(file).slice(24, 36));
const early = '2030-01-01T10:00:00Z', late = '2030-01-02T10:00:00Z';

/** `uses`: {file number: [the libraries that it uses]}. `isNew`: they have something that it has not taken. `ends`: how each file ends, by its number. */
export function bench(t, { uses, isNew = true, ends = {}, missing = [], needs, save, download } = {}) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'penpot-cli-take-'));
  t.after(() => fs.rmSync(home, { recursive: true, force: true }));
  const numbers = [...new Set([...Object.keys(uses).map(Number), ...Object.values(uses).flat()])].sort((a, b) => a - b);
  const files = numbers.map(n => ({ id: idOf(n), name: `File ${n}`, project: 'Shop', team: 'Ours', teamId: 't', isShared: Object.values(uses).flat().includes(n) }));
  const asked = { jobs: [], saves: [], downloads: [], fonts: [] };
  const server = {
    files: async () => files,
    links: async id => (uses[Number(id.slice(24))] ?? []).map(n => ({ id: idOf(n), name: `File ${n}`, isIndirect: false, syncedAt: early, modifiedAt: isNew ? late : early })),
    users: async id => Object.entries(uses).filter(([, l]) => l.includes(Number(id.slice(24)))).map(([n]) => idOf(n)),
    fonts: async () => [],
    asset: async address => { asked.fonts.push(address); return Buffer.from('a font'); },
  };
  const programs = {
    history: path.join(home, 'history'), cache: path.join(home, 'cache'), renderer: 'renderer', check: async () => {},
    needs: async file => needs?.(JSON.parse(fs.readFileSync(file, 'utf8'))) ?? { fonts: [], libraries: [] },
    async update(file) {
      const job = JSON.parse(fs.readFileSync(file, 'utf8'));
      asked.jobs.push({ ...job, numbers: job.files.map(x => numberOf(x.file)) });
      fs.writeFileSync(job.answer, JSON.stringify({ files: job.files.map(x => { const end = ends[numberOf(x.file)]; return { file: x.file, parts: [['all of it', 1500]], changes: 3, asked: {}, ...(typeof end === 'function' ? end(job) : end) }; }) }));
    },
    async save(command, job) {
      if (command === 'download') {
        asked.downloads.push(job);
        if (download) return download(job);
        const there = job.files.filter(id => !missing.includes(Number(id.slice(24))));
        return { files: there.map(id => { const to = path.join(job.to, `${id}.transit`); fs.writeFileSync(to, 'a file'); return { id, name: `File ${Number(id.slice(24))}`, 'team-id': 't', 'project-id': 'p', revn: 7, path: to }; }), missing: job.files.filter(id => !there.includes(id)) };
      }
      asked.saves.push({ command, ...job });
      return save?.(command, job, programs) ?? { state: job.dry ? 'DRY RUN' : job.files.length ? 'SAVED' : 'NOTHING TO CHANGE', ...(!job.dry && job.files.length && { job: job.record.id ?? 'one' }), written: job.files.map(x => ({ id: x.id, name: 'File', revn: 2 })) };
    },
  };
  return {
    asked, home, history: name => JSON.parse(fs.readFileSync(path.join(home, 'history', name), 'utf8')),
    run: (request = {}) => update(request, { server, programs, say: () => {} }),
  };
}
