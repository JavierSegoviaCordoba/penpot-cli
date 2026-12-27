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

*Example of a rule for both names: `{ "own": [{ "component": "Table row", "path": "cells(\\[\\])? > .*", "attrs": ["width"] }] }`.*

More: [operations](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/operations.md), [jobs](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/jobs.md), and [what a write does](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/README.md#what-a-write-does).
