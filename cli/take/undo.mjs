// `undo` with `penpot-save` alone.
import { Lacking, programs as inRust } from './programs.mjs';
import { saved } from './saving.mjs';

/** `job`: the last one that is not undone if it is not said. `marks`: the keys of plugins that only say that something changed. */
export async function undo({ job, dry = false, marks = {} }, { account, engine, say = text => console.error(`... ${text}`), programs = inRust({ account, engine, say }) }) {
  const started = Date.now();
  try {
    await programs.check();
    return { ...await saved(programs, 'undo', { ...(job && { job }), dry, marks, record: { ask: `${process.pid}-${started}` } }), seconds: (Date.now() - started) / 1000 };
  } catch (error) {
    if (error instanceof Lacking) return { state: 'NOTHING WRITTEN', error: error.message, lacks: error.lacks };
    throw error;
  }
}
