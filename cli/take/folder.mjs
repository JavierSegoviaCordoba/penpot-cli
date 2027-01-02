// A folder for the files of one command, that goes when it ends. The ones of a command that was killed go with the next one.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const lives = pid => { try { process.kill(pid, 0); return true; } catch (error) { return error.code === 'EPERM'; } };

export function folderOf(name, up = path.join(os.tmpdir(), `penpot-cli-${os.userInfo().uid}`)) {
  fs.mkdirSync(up, { recursive: true, mode: 0o700 });
  for (const x of fs.readdirSync(up)) {
    const pid = new RegExp(`^${name}-(\\d+)-`).exec(x)?.[1];
    if (pid && !lives(Number(pid))) fs.rmSync(path.join(up, x), { recursive: true, force: true });
  }
  const folder = fs.mkdtempSync(path.join(up, `${name}-${process.pid}-`)).replaceAll('\\', '/');
  return { folder, drop: () => fs.rmSync(folder, { recursive: true, force: true }) };
}
