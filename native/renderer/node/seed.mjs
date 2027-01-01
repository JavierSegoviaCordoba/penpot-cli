// The same seed for the tables of the renderer as src/host.rs gives, so that its answers come in the same order.
import crypto from 'node:crypto';

const MASK = (1n << 64n) - 1n;

/** From here on, whoever asks this process for random bytes gets these. Only for a process that does nothing else. */
export function fixSeed() {
  crypto.randomFillSync = view => view.set(next(view.length));
}

let seed = 0x9E3779B97F4A7C15n;
export function restart() {
  seed = 0x9E3779B97F4A7C15n;
}

function next(size) {
  const bytes = Buffer.alloc(Math.ceil(size / 8) * 8);
  for (let at = 0; at < bytes.length; at += 8) {
    seed ^= seed >> 12n;
    seed ^= (seed << 25n) & MASK;
    seed ^= seed >> 27n;
    bytes.writeBigUInt64LE((seed * 0x2545F4914F6CDD1Dn) & MASK, at);
  }
  return bytes.subarray(0, size);
}
