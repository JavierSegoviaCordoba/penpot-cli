// Out of memory is of the computer, now: the programs have nothing to learn of it.
import { Refusal } from '../print.mjs';

/** As Rust, Windows and Linux say it. Linux kills a program when there is none left, and says nothing. */
const says = /memory allocation of \d+ bytes failed|out of memory|cannot allocate memory|not enough memory|paging file is too small|ended with SIGKILL|os error (1455|8|12)\b/i;

export const isMemory = text => says.test(text ?? '');
export const noMemory = 'there is not enough memory free in this computer: close other programs and run it again';

/** Fails with that when it is the reason. */
export function checkMemory(text) { if (isMemory(text)) throw new Refusal(noMemory); }
