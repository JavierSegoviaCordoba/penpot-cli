// PNG written by hand, with each way that a line of them can be written, for the tests that read them.
import { crc32, deflateSync } from 'node:zlib';

const chunk = (type, bytes) => {
  const body = Buffer.concat([Buffer.from(type), bytes]), out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(bytes.length); body.copy(out, 4); out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
};
const paeth = (a, b, c) => { const p = a + b - c, [x, y, z] = [a, b, c].map(v => Math.abs(p - v)); return x <= y && x <= z ? a : y <= z ? b : c; };

/** `at(x, y)` gives the channels of each pixel; `filters`, one after another, how each line is written; `type`: 0 gray, 2 rgb, 4 gray and alpha, 6 rgb and alpha. */
export function painted(width, height, at, { filters = [0], type = 6, bits = 8 } = {}) {
  const step = { 0: 1, 2: 3, 4: 2, 6: 4 }[type] ?? 1, lines = Array.from({ length: height }, (_, y) => Array.from({ length: width }, (_, x) => at(x, y)).flat());
  const rows = lines.map((line, y) => {
    const filter = filters[y % filters.length], up = lines[y - 1] ?? line.map(() => 0);
    return [filter, ...line.map((v, i) => {
      const a = line[i - step] ?? 0, b = up[i], c = up[i - step] ?? 0;
      return (v - [0, a, b, (a + b) >> 1, paeth(a, b, c)][filter]) & 255;
    })];
  });
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width); head.writeUInt32BE(height, 4); head[8] = bits; head[9] = type;
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.from(rows.flat()))), chunk('IEND', Buffer.alloc(0))]);
}
