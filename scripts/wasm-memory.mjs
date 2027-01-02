// How much memory a WebAssembly module asks for when it starts. The renderer of Penpot asks for 270 MB, and hardly uses more than 20 to lay out a file; its memory grows
// by itself. Windows counts as taken all that is asked for, and there is a renderer for each file that is done at the same time.

const memorySection = 5, page = 65536;

/** A number in LEB128 and where it ends. */
function read(bytes, at) {
  let value = 0, shift = 0, byte;
  do { byte = bytes[at]; at += 1; value += (byte & 127) * 2 ** shift; shift += 7; } while (byte & 128);
  return { value, at };
}

/** The same module, that starts with `mb` MB when it asked for more. Every other byte is the same, as the number is written as long as it was. */
export function startingWith(mb, wasm) {
  const bytes = Buffer.from(wasm);
  for (let at = 8; at < bytes.length;) {
    const id = bytes[at], length = read(bytes, at + 1);
    if (id === memorySection) {
      const flags = read(bytes, length.at).at, start = flags + 1, { value, at: end } = read(bytes, start), wanted = Math.ceil(mb * 1e6 / page);
      for (let i = start, rest = wanted; value > wanted && i < end; i += 1, rest = Math.floor(rest / 128)) bytes[i] = (rest % 128) | (i < end - 1 ? 128 : 0);
      return bytes;
    }
    at = length.at + length.value;
  }
  return bytes;
}
