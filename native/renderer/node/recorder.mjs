// Writes down every call that a program makes to the renderer: a tape, that src/tape.rs plays. One step in each line, in JSON.
import fs from 'node:fs';

const u32 = (heap, at) => heap.readUInt32LE(at);
const list = size => (heap, at) => 4 + u32(heap, at) * size;

// The functions that answer a place in the memory, and how many bytes there are.
const sizes = {
  calculate_bool: list(28),
  calculate_position_data: list(36),
  convert_stroke_to_path: list(28),
  current_to_path: list(28),
  get_fonts_for_shape: list(24),
  get_grid_coords: () => 8,
  get_selection_rect: () => 40,
  get_text_dimensions: () => 20,
  propagate_modifiers: list(40),
  render_shape_raster: (heap, at) => 12 + u32(heap, at),
};
const silent = new Set(['_alloc_bytes', '_malloc', '_main']);

/** Changes the functions of a renderer that has just started: they do the same and write it down in `file`. */
export function record(renderer, file) {
  const out = fs.openSync(file, 'w'), heap = () => Buffer.from(renderer.HEAPU8.buffer);
  let lines = [], given = null;
  const flush = () => { if (lines.length) fs.writeSync(out, lines.join('')); lines = []; };
  process.on('exit', flush);

  const alloc = renderer._alloc_bytes;
  renderer._alloc_bytes = size => {
    const at = alloc(size) >>> 0;
    given = { at, size };
    return at;
  };
  for (const [name, call] of Object.entries(renderer)) {
    if (!name.startsWith('_') || typeof call !== 'function' || silent.has(name)) continue;
    const plain = name.slice(1), size = sizes[plain];
    renderer[name] = (...numbers) => {
      const step = { call: plain, numbers: numbers.slice(0, call.length).map(Number) };
      while (step.numbers.length < call.length) step.numbers.push(0);
      // JSON has no NaN, and an integer that JavaScript does not have is a zero.
      step.numbers = step.numbers.map(number => Number.isFinite(number) ? number : 0);
      if (given) step.given = heap().toString('hex', given.at, given.at + given.size);
      given = null;
      try {
        const answer = call(...numbers);
        if (size && answer) step.answer = { [plain === 'propagate_modifiers' ? 'moved' : 'bytes']: heap().toString('hex', answer >>> 0, (answer >>> 0) + size(heap(), answer >>> 0)) };
        else if (answer !== undefined) step.answer = { number: Number(answer) };
        return answer;
      } catch (error) {
        step.answer = { failure: String(error) };
        throw error;
      } finally {
        lines.push(`${JSON.stringify(step)}\n`);
        if (lines.length > 500) flush();
      }
    };
  }
  return { flush };
}
