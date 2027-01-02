# The plan of the save

`penpot-save` is the one door to write, as `write.cljs`, in a process that holds one file at a time. It takes changes that are worked out already, looks at all
of them, sends them, reads them back and, if anything is not as it must be, puts everything back. What it leaves on the disk is what `history.cljs` leaves, so
either program undoes what the other one saved.

## Commands

All of it is a library: `ready::prepare` takes a file that is open with its changes, or how it has to end, and leaves everything ready on the disk, so who calls
lets the file go; `Writer::write_all` writes the ones that are ready as one thing; `undo::prepare_undo` makes an undo ready. The program is thin over it.

The job comes as JSON, from a file or from the input (`-`). Each line of the output is JSON: `{"step": ...}` while it works, and one answer at the end.

| Command | Does |
|---|---|
| `save <job>` | guard, save point, history, write, read back, and everything back when one fails |
| `undo <job>` | puts back what a write of the history changed, by this program or the other one |
| `finish <job>` | puts back the writes that were cut in the middle |
| `download <job>` | brings files to the cache that `penpot-cli` keeps and, with `to`, to a folder. With `free`, first looks that nobody has open the ones that will be written |

The account comes from the environment, as in `server.cljs`: `PENPOT_CLI_ACCOUNT`, or `PENPOT_CLI_SERVER` with `PENPOT_CLI_TOKEN` or `PENPOT_CLI_SESSION`. A job with an
account inside is refused, and no error, line or file says one.

## States

`SAVED`, `NOTHING TO CHANGE`, `DRY RUN`, `NOTHING WRITTEN`, `ROLLED BACK`, `ROLLBACK FAILED` and `NOT KNOWN`, with the meaning that they have in `write.cljs`. A program that dies leaves
a record as `WRITING` without a clock, and the next one puts it back.

## The order of a save

0. **Cut ones first**: a write of the same files that a program left in the middle goes back before they are read.
1. **Ready**, one file after another, and each one is let go: the file as it was, its changes, the guard, how each layer ends (`forward`), and the messages. What
   is worked out waits on the disk. Any problem: nothing is written.
2. **Free and as it was**: nobody has any of the files open, and each one has the revision that it was read with.
3. **History** on the disk: what changes in each file, the record as `WRITING`, and its clock.
4. **Each file**: save point, messages, and read back. Without an answer the server is asked what it has, and nothing is sent twice.
5. The libraries that were taken are marked, and only then `SAVED`. Or everything goes back, the last file first.

## Where each part comes from

| Part | Here | From |
|---|---|---|
| A file whose changes of any kind are applied | `src/state` | `changes.cljc`, `components_list.cljc`, `pages_list.cljc` of Penpot; the layers are of `native/engine` |
| What changed, and how to go back | `src/delta` | `delta`, `forward`, `back` of `history.cljs` |
| The guard | `src/ready/guarded.rs` | `native/checks` |
| The messages, and where they are cut | `src/message.rs`, `src/ready/messages.rs`, `src/parts` | `in-parts` of `write.cljs`, `parts.cljs` |
| The history on the disk | `src/history` | the end of `history.cljs` |
| The server, its account and its patience | `src/server` | `server.cljs` |
| Who has a file open | `src/presence` | `files.cljs` |
| The copies of the files | `src/files` | `cache.cljs`, `download` of `files.cljs` |
| Send, read back, go back | `src/write` | `write.cljs`, `together.cljs` |
| Undo | `src/undo.rs` | `undo` of `commands.cljs` |

## What is different on purpose

- What is read back is compared with no tolerance. Only the dates, and the id that the server gives to a picture of another file, may be others.
- Going back has worked when every number is the one of before, and not only near.
- A save that is too big is cut by its boards. Penpot's own validation of a file is not ported: the tree of layers is looked at in the same way, and everything
  that components, copies and variants join has to be wholly before or wholly after in each step. It is stricter, so what it cannot cut goes whole, and says why.
