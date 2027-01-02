# Writing without surprises

1. **Save a version first**: `penpot-cli save "Shop/App" "before the new buttons"`, or `penpot-cli tag <name> <file...>` for several files at once.
2. **Try it with `--dry`.** It says what it would change and writes nothing.
3. **Write it once.** Use the command that says it (`text`, `switch`, `swap`, `token`...), `do` for many changes of a file, and `run` for several files.
   `script` is for what the [operations](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/operations.md) do not have.
4. **Read the answer.** `SAVED BUT NOT RIGHT` is saved, and with faults. `NOTHING WRITTEN` says why.
5. **Look at it**: `check`, and `picture` of what changed, in each theme.

If it is wrong, `penpot-cli undo` puts the last write back, and `penpot-cli history` lists them.

## Rules

- **Change the component, not its copies.** The change goes to all the files that use it, in the same write.
- **A file behind its library takes no change** until `penpot-cli update`. `penpot-cli status --all` says which ones are.
- **`The Rust engine has to learn this` is a fault of penpot-cli, not of the design.** Nothing was written. Tell the person what it says and where to report it, and ask before running the command
  with `--engine page` that it gives: it is slower and does the same.
- **When it refuses, read what it says.** It is a text, a token or a layer that nobody asked to change. `--allow` is for a change that you want, and the
  narrow one: `--allow "layers:Old banner"` and not `--allow layers`.
- **Do not write in a file that somebody has open.** With a session it is refused; with a token nobody says it.
- **Tokens and not numbers.** A value written by hand takes off the token of that attribute.
- **Before renaming a layer, look for who names it**: the file of `PENPOT_CLI_RULES`, scripts, and the project. A rule that lets the copies keep the width of
  `cells[]` does nothing when the layer is `cells`, and the next `update` or `reset` makes all the columns equal. Change the rule first; its `path` is a
  regular expression, so it can take both names.
- **A job with a piece that fails writes nothing**: read which one failed (`bad`) and which ones wait for it (`waits`), mend it and `resume`. `--independent` writes the
  pieces that do not need it, and ends with exit code 6. Use it only when a part of the job is good on its own, as many files that have nothing to do with each
  other, and never to get past a failure: what is left out is still to be done.
- **One writer at a time** in a library and the files that use it.

## What gets other ids, or loses something

Read the `tree` again after each of these writes, and before the next one. An id from before can be of a layer that is not there any more.

| After | Look at |
|---|---|
| `switch`, `swap` | The layers inside are new, with other ids. What the copy says of a layer stays if the new component has one with the same name and kind in the same place. The words stay only where both components say the same |
| `duplicate`, `copy` | Only the new layer has an id that you know (`as`). What is inside is changed in a second write, with the ids of a new `tree` |
| `duplicate-page` | Each layer of the new page has an id of its own, and the ones that you read before are of the first page. In a page that was duplicated with an older version, both can have the same ids: a change by id is not clear there |

- **So draw in two writes**: first the structure (boards, copies, variants), then the words, the names and what each layer means.
- In a job, put the `ops` of a file before its `switch` pieces: the ids of those `ops` are from before the switch.
- `--allow content` is what a `switch` with other words inside asks for. Put the words back in the next write, and look at the picture.
- Write a small program that makes the list of operations from the `tree`, when it is for more than one board: the wide and the narrow one get the same change.

## Big files

- `tree --json --depth 14` once into a file, and look in it as many times as you need. Each command that reads the whole file takes some seconds.
- `blueprint json`, `tree` and `picture` of different files can run at the same time. The writes, one after the other.

*Example of a rule for both names: `{ "own": [{ "component": "Table row", "path": "cells(\\[\\])? > .*", "attrs": ["width"] }] }`.*

More: [operations](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/operations.md), [jobs](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/jobs.md), and [what a write does](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/README.md#what-a-write-does).
