// Why a process that died did it, from what it wrote. The command line and the program read it with this.
const gb = bytes => `${(bytes / 2 ** 30).toFixed(1)} GB`;

/** Whether it died because there was no memory. */
export const noMemory = text => /out of memory|allocation failed|cannot enlarge memory/i.test(text);

/** In words, or nothing if it does not say it. Node writes a page of numbers when it has no memory left, and any other error with its stack. `total` and `free`: the memory of the computer. */
export function reasonIn(text, { total, free }) {
  if (noMemory(text)) {
    const used = [...text.matchAll(/Mark-Compact[^\n]*? ([\d.]+) \([\d.]+\) -> /g)].at(-1)?.[1];
    return `there was no memory left for it${used ? `, it was using ${gb(used * 2 ** 20)}` : ''}. This computer has ${gb(total)}, and ${gb(free)} are free now: close other programs, or ask for fewer files at once`;
  }
  return text.split('\n').map(line => line.trim()).findLast(line => /^(Uncaught )?[\w.]*(Error|Exception)\b.*: |^#? ?(FATAL|Fatal) /.test(line));
}
