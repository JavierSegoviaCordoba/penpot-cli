// The pixels of two pictures, one against the other. Two PNG with other bytes can be the same picture; two with the same pixels are.
const zlib = process.getBuiltinModule('node:zlib'); // the compiler of the program does not take an import of Node here

const channels = { 0: 1, 2: 3, 4: 2, 6: 4 };
const signature = '89504e470d0a1a0a';

/** The pixel before it (`left`), the one of the line above and the one before that: what each line of a PNG is written against. */
function paeth(left, up, corner) {
  const p = left + up - corner, a = Math.abs(p - left), b = Math.abs(p - up), c = Math.abs(p - corner);
  return a <= b && a <= c ? left : b <= c ? up : corner;
}

/** Undoes what each line of a PNG was written against, in its place. Each line begins with a byte that says what that was. */
function unfiltered(raw, line, height, step) {
  for (let y = 0, from = 1; y < height; y++, from += line + 1) {
    const filter = raw[from - 1], over = from - line - 1;
    for (let x = 0; filter && x < line; x++) {
      const left = x < step ? 0 : raw[from + x - step], up = y ? raw[over + x] : 0, corner = y && x >= step ? raw[over + x - step] : 0;
      raw[from + x] += filter === 1 ? left : filter === 2 ? up : filter === 3 ? (left + up) >> 1 : paeth(left, up, corner);
    }
  }
  return raw;
}

/** A PNG of 8 bits, without interlacing, as the renderer writes it: { width, height, data }, four bytes for each pixel. */
export function pixels(png) {
  const file = Buffer.from(png.buffer, png.byteOffset, png.byteLength);
  if (file.toString('hex', 0, 8) !== signature) throw new Error('it is not a PNG');
  let width, height, kind;
  const parts = [];
  for (let at = 8; at < file.length;) {
    const size = file.readUInt32BE(at), name = file.toString('latin1', at + 4, at + 8), part = file.subarray(at + 8, at + 8 + size);
    if (name === 'IHDR') {
      width = part.readUInt32BE(0); height = part.readUInt32BE(4); kind = channels[part[9]];
      if (part[8] !== 8 || !kind || part[12]) throw new Error('it is a PNG of another kind: 8 bits for each channel, without a palette and without interlacing');
    } else if (name === 'IDAT') parts.push(part);
    at += size + 12;
  }
  const line = width * kind, raw = unfiltered(zlib.inflateSync(Buffer.concat(parts)), line, height, kind), data = new Uint8Array(width * height * 4), gray = kind < 3;
  for (let y = 0, to = 0; y < height; y++) {
    for (let p = y * (line + 1) + 1, end = p + line; p < end; p += kind, to += 4) {
      data[to] = raw[p]; data[to + 1] = raw[gray ? p : p + 1]; data[to + 2] = raw[gray ? p : p + 2];
      data[to + 3] = kind === 4 ? raw[p + 3] : kind === 2 ? raw[p + 1] : 255;
    }
  }
  return { width, height, data };
}

/**
 * What is different between two pictures, or null if they are the same: how many pixels, their share of the biggest of both, the most that a channel differs
 * (of 255), and the box that has all of them. What only one of them has, because it is bigger, is different.
 */
export function compare(before, after) {
  const a = pixels(before), b = pixels(after), width = Math.max(a.width, b.width), height = Math.max(a.height, b.height);
  let count = 0, most = 0, left = width, top = height, right = -1, bottom = -1;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    let far = 255;
    if (x < a.width && x < b.width && y < a.height && y < b.height) {
      const p = (y * a.width + x) * 4, q = (y * b.width + x) * 4;
      far = 0;
      // the colour of what cannot be seen does not count
      if (a.data[p + 3] || b.data[q + 3]) for (let i = 0; i < 4; i++) far = Math.max(far, Math.abs(a.data[p + i] - b.data[q + i]));
    }
    if (!far) continue;
    count++;
    most = Math.max(most, far);
    left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = Math.max(bottom, y);
  }
  return count ? { pixels: count, share: count / (width * height), most, box: [left, top, right - left + 1, bottom - top + 1], before: [a.width, a.height], after: [b.width, b.height] } : null;
}

/**
 * The different pixels that are in none of those areas, [x, y, width, height]: { pixels, box }, or null. Each picture is put at its corner, in the same pixels
 * as the areas.
 */
export function outside(before, after, { beforeAt, afterAt, areas }) {
  const a = pixels(before), b = pixels(after), [ax, ay] = beforeAt, [bx, by] = afterAt;
  const at = (image, x, y) => (x >= 0 && y >= 0 && x < image.width && y < image.height ? (y * image.width + x) * 4 : -1);
  const allowed = (x, y) => areas.some(([l, t, w, h]) => x + 1 > l && x < l + w && y + 1 > t && y < t + h);
  let count = 0, left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (let y = Math.min(ay, by), endY = Math.max(ay + a.height, by + b.height); y < endY; y++) {
    for (let x = Math.min(ax, bx), endX = Math.max(ax + a.width, bx + b.width); x < endX; x++) {
      const p = at(a, x - ax, y - ay), q = at(b, x - bx, y - by), seen = (p < 0 ? 0 : a.data[p + 3]) || (q < 0 ? 0 : b.data[q + 3]);
      let same = !seen;
      if (seen && p >= 0 && q >= 0) same = [0, 1, 2, 3].every(i => a.data[p + i] === b.data[q + i]);
      if (same || allowed(x, y)) continue;
      count++;
      left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = Math.max(bottom, y);
    }
  }
  return count ? { pixels: count, box: [left, top, right - left + 1, bottom - top + 1] } : null;
}
