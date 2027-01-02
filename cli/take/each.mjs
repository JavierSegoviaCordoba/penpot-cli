/** `work` with each thing of a list, some of them at the same time. The answers are in the order of the list. */
export async function each(list, work, together = 8) {
  const answers = [], rest = list.entries();
  const worker = async () => { for (const [i, x] of rest) answers[i] = await work(x); };
  await Promise.all(Array.from({ length: Math.min(together, list.length) }, worker));
  return answers;
}
