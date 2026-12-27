// What this program has of Penpot's page: the functions that are copied as they are, and the ones that are done again by hand here.
import { compare } from './compare.mjs';

export const copied = (before, after, pieces) => pieces.flatMap(({ to, from }) => from.flatMap(([file, names]) => compare(before, after, file, names).map(x => ({ ...x, ours: to }))));

export const byHand = (before, after, adapted) => adapted.flatMap(({ file: ours, names: mine, from }) =>
  from.flatMap(([file, names]) => compare(before, after, file, names).map(x => ({ ...x, ours: mine ? `${ours} (${mine.join(', ')})` : ours }))));
