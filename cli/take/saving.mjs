// What is asked to `penpot-save`, also when it goes away without an answer.
import { history as historyIn } from './history.mjs';
import { afterCrash, savedOf } from './saying.mjs';

/** The answer of a command that writes, as the program in memory says it. `job.record.ask`: who asks, so that it is found in the history. */
export async function saved(programs, command, job) {
  const answer = await programs.save(command, job);
  if (answer.ended === undefined) return savedOf(answer);
  if (job.dry) return { state: 'NOTHING WRITTEN', error: answer.ended };
  // What it left in the middle goes back.
  const { ended, error } = await programs.save('finish', {});
  return afterCrash(historyIn(programs.history).records().find(x => x.ask === job.record.ask), answer.ended, ended ?? error);
}
