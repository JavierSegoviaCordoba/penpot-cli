# Working on penpot-cli

A command line program that reads and changes Penpot files with Penpot's own code. To **use** it, read the skill [`penpot-cli`](skills/penpot-cli/SKILL.md);
this page is for changing it. To go to a newer Penpot, read the skill [`penpot-update`](skills/penpot-update/SKILL.md).

## Build and test

It needs Node 24, Java 21 and git.

```sh
npm install
npm run build             # what it takes from Penpot, the compiled source and the renderer, into build/
npm test                  # needs no server
npm run test:server       # makes a project of its own in the server of `login`, tries every kind of write there and deletes it
npm run test:temporary    # the same against a Penpot of the version in use that it starts in Docker and takes down, with an invented account
npm run changes           # looks for a newer Penpot and says what it changes in what is taken from it; it changes nothing
npm run pins              # writes what is only a number of the version of Penpot in use: commits, the layer of the renderer, versions of libraries
```

`npm test` builds the program again when its source is newer. Run `test:server` only against a Penpot of your own.

## Structure

| Folder | |
|---|---|
| `cli/` | What a person sees: the commands and their options (`commands.mjs`), names of files and layers, the account, what is printed |
| `cli/format/` | What a program reads with `--json`, a file for each kind of answer. [docs/json.md](docs/json.md) says it, field by field |
| `cli/extensions/` | The extensions: where they come from, how they are checked, their rules, commands and data |
| `src/penpot_cli/` | The program, in ClojureScript: it opens a file as the page of Penpot does, works out the changes and saves them |
| `src/penpot_cli/ops.js` | The operations of `do` |
| `scripts/` | The build, the tests, `vendor.mjs`, that brings Penpot, `changes.mjs`, that says what a newer one changes, and `update.mjs`, that writes its numbers |
| `scripts/ci/` | How a workflow runs a check with a limit, and what it says of it in its page and in the pull request |
| `.github/` | Renovate, that looks for a newer Penpot, and `penpot-update`, that checks it |
| `scripts/penpot/` | What is taken from Penpot: the versions (`pins.mjs`), the functions copied as they are (`pieces.mjs`) and the ones done again by hand here (`adapted.mjs`) |
| `stand-in/` | Empty packages in the place of what the page needs and the program does not |
| `test/unit/`, `test/cli/`, `test/scripts/`, `test/server/` | The program, the command line, the scripts, and a real server |
| `test/fixtures/design/` | A small invented design, read with `--design` |

Each file begins with a comment that says what it is for. A new test of the program is also added to `test/unit/penpot_cli/unit.cljs`.

## Rules

1. **All or nothing.** A write is worked out whole, saved, read back and, if it is not what was worked out, put back. There is one door to write: `write.cljs`.
   `--independent` only leaves whole pieces of a job out before that (`branches.cljs`), and two pieces that cannot be proved independent are not.
   What takes much memory is a job of the one queue, `queue.cljs`, and only what sends nothing to the server is repeated by itself.
2. **Never in silence.** What Penpot does not take, drops or changes by itself is an error that says the layer and what to do. A command ends or fails with
   its reason: it never hangs.
3. **Refuse what nobody asked for.** A text, a token or a layer that would change without being in the command goes through the guard, `guard.cljs`.
4. **An automatic fix has one right answer and loses nothing.** If not, it is `ASK` or it is for a person.
5. **No plugin inside.** What a Penpot plugin keeps in a file is known only by its [extension](docs/extensions.md).
6. **No project inside.** No name, id or size of a design; examples and test data are invented, and so are the ids: do not paste the ones of a real file.
7. **For people and for programs.** Each answer has its `--json` and its exit code. A program is never asked anything. Its format is a promise: what takes a field
   away, changes one or adds a `type` makes `format` go up (`cli/format/envelope.mjs`), and it has a test.
8. A fault is mended with a test that failed before.
9. Everything in English, with LF at the end of the lines. See [.editorconfig](.editorconfig).
10. Small files, one thing in each: people review them. Never a file of a thousand lines. A test may be longer, but what
    can be reused goes in a file of its own.
11. Penpot's code is taken as it is, by `scripts/vendor.mjs`, and never copied into this repository. What has to be done again here, because there it needs a
    browser or a server, is declared in `scripts/penpot/adapted.mjs` with its original, so that `npm run changes` watches it.
12. A workflow has the least permissions, no secret, a limit in every job and step, and no cache that nobody would read again. Its logic goes in `scripts/ci`,
    with tests, and its actions are the ones of [JavierSegoviaCordoba/actions](https://github.com/JavierSegoviaCordoba/actions) when there is one.

With a change that is seen from outside, update its page in [docs](docs), the skill if it teaches that, and [CHANGELOG.md](CHANGELOG.md).
