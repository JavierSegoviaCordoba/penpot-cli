# PenPot CLI

Reads and changes [Penpot](https://penpot.app) files from the command line, without opening the page. It runs Penpot's own code (the page, without a
screen), so a change is the one that the page would make. The result was compared with the page for the [operations](docs/operations.md) that it has.

It is for people and for programs: tables for a person, `--json` for a program, and the same exit codes.

It is not an official Penpot project.

## Install

It needs Penpot 2.20.0. With another version it reads and does not write. To build it: Node 24, Java 21 and git, and
[Rust](https://rustup.rs) 1.99 or newer to [take libraries](#libraries-in-rust) in seconds.

```sh
git clone https://github.com/JavierSegoviaCordoba/penpot-cli.git
cd penpot-cli
npm install
npm run build
npm link
penpot-cli login https://design.example.com
```

`login` asks for the email and the password once, and keeps only the session. Without a server, see [a design in a folder](#a-design-in-a-folder).

## Use

```sh
penpot-cli files                                                          # Team/Project/File
penpot-cli find "Shop/Screens" "Pay"                                      # which layer is it?
penpot-cli text "Shop/Screens" "Checkout > Pay button > Label" "Pay now"
penpot-cli switch "Shop/Screens" "Checkout > Pay button" State=Disabled   # another variant
penpot-cli picture "Shop/Screens" Checkout --out pictures
penpot-cli picture "Shop/Screens" Checkout --language es                   # with the translations that an extension keeps
```

`penpot-cli --help` lists every command and `penpot-cli <command> --help` its options. Files and layers go by their name or their id. If a name can be
two things, a person is asked and a program gets the list and exit code 1. `--json` gives the whole answer, in [a format that does not change in silence](docs/json.md).

- [Many changes in one file: `do`, `script`](docs/operations.md)
- [Many changes in several files as one: `run`](docs/jobs.md)
- [A design in a folder, and mending its faults](docs/design-folder.md)
- [What the plugins add: `extension`](docs/extensions.md)
- [What a program reads: `--json`](docs/json.md)

## A picture in other themes

```sh
penpot-cli picture "Shop/Screens" Checkout --theme "Mode/Dark" --theme "Brand/Blue"   # one picture, with both
penpot-cli picture "Shop/Screens" Checkout --themes themes.json                       # a picture for each combination of the list
```

One theme of each group is on at the same time, and a design has the groups that it wants. One that is not said stays as the file has it. See
[several themes at the same time](docs/json.md#several-themes-at-the-same-time). When a picture is not whole, because a token has no value there or it has a drawing that is not
painted, it says so and the exit code is 6.

## A picture in another language

`picture --language <code>` paints the boards with the words of that language, and lays them out again as the page of Penpot would if somebody wrote them. Nothing is
saved. The words come from the [extension](docs/extensions.md) of the plugin that keeps the translations. It says which texts that are seen stay as they are, and
why, and which ones some board cuts now and did not before. `--json` gives both lists as `untranslated` and `unfit`. It goes with `--theme`, and not with `--design`.

## A design in a folder

`files`, `find`, `tree`, `layer`, `components`, `tokens`, `check`, `picture` and `fixes` can read files that were downloaded before, with
`--design <folder>`. No account and no server are needed: that is how a build, a test or an agent can look at a design that is not on the computer.

```sh
penpot-cli tree library --design build/design
penpot-cli fixes --design build/design --out analysis
```

What the folder has, and what its JSON does not say, is in [docs/design-folder.md](docs/design-folder.md).

## Mending faults

`fixes` lists what is wrong in a design, each fault with an id that a person can read, why, and, when there is an answer, its fix. It writes nothing.
`fix` writes the fixes, all of them or none.

```sh
penpot-cli fixes "Shop/Library" --out analysis                  # faults.json, and a picture of before and after for each fix
penpot-cli fix "Shop/Library"                                   # the sure fixes
penpot-cli fix "Shop/Library" --only panel-brand-dot-color      # one marked ASK, because you chose it
penpot-cli undo                                                 # the last write, whatever it was
```

| In `fixes` | Meaning | `fix` with no `--only` |
|---|---|---|
| `FIX` | the value of a layer is not the one of the token that it has, or a drawing has another size and its lines did not go with it; a drawing is out of its box; a copy lost the token of its component and kept its value; a copy has a piece that follows nothing, because its component made that one again: one right answer | writes it |
| `ASK` | the fix is a token that was found only because its value is equal (a colour or a number by hand that one token has), and it may be by chance; or the rule of an [extension](docs/extensions.md) has several proposals, and `--only <id>:2` chooses the second one | does not write it: it says how many it left and that `--only <id>` writes them |
| `PERSON` | there is no single answer (two tokens with that colour or number, a number that no token has, a copy that is not like its component) | nothing to do |

`fix` looks for the faults again before it writes. It refuses an id that does not exist, that has no fix or that is the id of several faults, and, with
`--design`, a file that has changed on the server since it was downloaded. `--dry` says what it would write.

## What a write does

- `--dry` says what it would change and writes nothing.
- It saves everything or nothing. It reads the files back and, if they are not what it worked out, it puts them back.
- A value that Penpot does not take is an error and not a silent no: a layer asked to go inside itself, or a weight that the font has not, and nothing is written.
- It refuses what nobody asked for: a text, a token or a layer that would change without being in the command. `--allow` accepts one kind of change.
- It does not write in a file that somebody has open. To know it, it needs a `login` with a password, the recommended
  way: with an access token (`login --token`) Penpot does not tell it who has a file open, and it writes without looking.
- A big save goes in parts of whole boards, one after the other, so that the server is never given too much at once. Every part leaves a right file and, if
  one is not taken, all of them go back.
- A change in a library goes to every file that uses it, in the same write.
- A file that is behind its libraries takes no other change until `penpot-cli update`. `penpot-cli status --all` says which ones are.
- A job can end `SAVED BUT NOT RIGHT`: it was written and a file has faults. `"verify": "must"` in the job writes nothing in that case.
- A job writes nothing if one of its pieces fails, and the ones that need it are not tried. With `--independent` (`"independent": true` in the job) it writes
  the ones that do not need it, as one thing, and says which ones are left out and why. See [jobs](docs/jobs.md#saving-what-does-not-need-the-piece-that-failed).
- `penpot-cli history` lists the writes and `penpot-cli undo [job]` puts one back, the last one if no job is said. The last 60 of each file can be put back.
- `penpot-cli tag <name> <file...>` saves a version with that name in several files: in all of them or in none. A name that one of them has is refused.

Exit codes: 0 done, 1 the command is not clear, 2 nothing written, 3 rolled back, 4 it could not be rolled back or it is not known how it ended, 5 `check`, `status`, `fixes` or `diff` found
something (it is not an error: a build reads the answer), 6 only a part was done: `--independent` left pieces out, or `fixes` or `diff` could not look at some file.

## What did I change without wanting to?

```sh
penpot-cli tag "before the new header" "Shop/Library" "Shop/App"
# ... a day of changes, of this program or of a person in Penpot ...
penpot-cli diff "Shop/App" "Shop/Library" --from "before the new header" --out changes
```

`diff` has two modes:

| Mode | It answers | Exit code 5 |
|---|---|---|
| `diff ... --from <version>` | which boards look different | if any board does |
| `diff ... --from <version> --expect <rules>` | [whether anything changed that you did not expect](#only-what-was-not-expected) | only if something was not expected |

It compares each file with that version of it and says which boards **look** different: how many pixels, by how much, where, and the layers that may be the
reason. `changes/<id of the file>/before` and `after` have a picture of each one, and of the ones that are only in one of both. `--json` gives the same to a
program. Without `--expect`, exit code 5 if any is different, 0 if none is. Nothing is written in Penpot.

- `--board "Checkout, Home"` compares only those screens, by name or id, and says how many it left out. Without it, all the boards of the files.
- `--from` is the whole name of a version, its id, or `last`: the one before the last write of this program. If a file does not have it, or has several
  with that name, nothing is looked at and it says so.
- The pixels decide: both states are painted here, with the same renderer. A board is not painted only when nothing that a picture has is different in its layers: a new
  name, the data of a plugin, a link, a token with the same value. The place of a board on its page is not its look.
- A difference of 1 of 255 counts too: `most` says how big the biggest one is.
- It is the file as it was saved. What changed in a library is seen in the file when the file takes it. The fonts are the ones of now in both.
- Several files are looked at in parallel, as many as fit in the memory.

### Only what was not expected

The second mode, only when you ask for it: `--expect` says what may look different. The boards whose differences are all said are listed as expected and counted
(`3 different: 1 surprises, 2 as expected`), with their pictures. The other differences are surprises, listed first with their layers, and only they give exit code 5.

One screen, and the only two layers of it that were going to change, each with all that is inside (the ids are the ones that `tree` and `check` print):

```sh
penpot-cli tree "Shop/App" Checkout                                       # the id of each layer
penpot-cli diff "Shop/App" --from "before the new total" --board Checkout \
  --expect "layer:11111111-0000-4000-8000-000000000001, layer:11111111-0000-4000-8000-000000000002"
```

After a change in a library, so that only what follows from it passes:

```sh
penpot-cli diff "Shop/App" --from "before the new button" --expect library
```

| Rule | What may be different |
|---|---|
| `layer:<id or name>` | how that layer is painted, and anything inside it. A name can be the end of the way to it: `Card > Title` |
| `library` | the same, for the copies of the components that changed in the libraries of the file since the version, which are said |
| `component:<name or id>` | the same, for one component and its copies |
| `board:<name or id>` | the same, for a board |
| `images` | how a layer that shows a picture, before and after, is painted: its picture, fills, strokes, corners, shadow, blur, opacity and blend mode |

- Anything out of what the rules say is a surprise. A layer that a rule is about still may not move, be resized, appear, go or be hidden: add `+box` to the rule
  for that (`images+box`, `library+box` when the new component has another size).
- A name of `layer:`, `board:` or `--board` that several have is refused, with the id of each one: it is never guessed. Each rule says how many layers it is
  about: `NO LAYER` is most likely a name that was not written right.
- The layers say it, not the pictures: a layer that was pushed, resized or painted by the change of another one is a surprise. The pictures are looked at
  too: a different pixel out of the expected layers, further than their shadows and lines go, is a surprise, as is a board that looks different without a layer that says why.
- `library` reads in each component when it changed the last time, so it also takes one that was changed and put back. A component that changed before the
  version and that the file took after it is not in the list, nor are the colors, typographies and tokens of a library. What it cannot work out (no library,
  one that cannot be read, a component without that moment) is said, and it is not expected.
- **What it does not see**: what gives the same pixels (a link, a name, a token with the same value, a move under what covers it); the place of a board on its page;
  the color of the page; boards that are hidden in both, that it counts; and what a library changed that the file did not take yet. It does not know if the new
  look is right: it knows that it is where you said.

## Copies that are different on purpose

`check` compares each copy with its component and `reset` puts it back. When a layer of a component takes its size or its colour from the place where
the copy is, say it in the name of that layer of the main component, or in the annotation of the component when it is the component itself:

| Mark | What a copy may have of its own |
|---|---|
| `@own: width` | that value; `height` and `color` too, with commas |
| `@own: all` | everything: a piece that wears what its place gives it, as an icon |

When the design cannot carry the marks, a JSON file named by `PENPOT_CLI_RULES` says the same from outside:

```json
{ "drawn": ["icon"], "families": ["-(light|dark)$"], "own": [{ "component": "Row", "path": "Label", "attrs": ["width"] }] }
```

`drawn` are components that are drawings, so their insides are not compared; `families` are the endings that make two tokens one family; `own` is the
`@own` of those layers.

## Settings

| Variable | |
|---|---|
| `PENPOT_CLI_SERVER`, and `PENPOT_CLI_TOKEN` or `PENPOT_CLI_SESSION` | the server and who is asking, where nobody can run `login`; they are kept in no file |
| `PENPOT_CLI_HOME` | where the session, the history and the downloaded files are kept, instead of the folder of the user |
| `PENPOT_CLI_CACHE_MB` | how much disk the downloaded files may take, 1000 MB if it is not said; `0` keeps none |
| `PENPOT_CLI_RULES` | the file of rules above. Each one has a program in memory of its own |
| `PENPOT_CLI_PAGES` | how many processes (pages, and the analyses of `fixes`) work at once at most, if they fit in the free memory; half of the cores if it is not said |
| `PENPOT_CLI_ENGINE` | who takes the libraries: `rust`, if it is not said, `page`, or the path of another program in Rust; see [below](#libraries-in-rust) |
| `PENPOT_CLI_MB` | the size where a big save is cut, in MB; see [jobs](docs/jobs.md#big-files) |
| `PENPOT_CLI_IDLE` | minutes without work before the program that stays in memory ends, 15 if it is not said; `0`, never. It ends after one when the computer is short of memory or there is a newer build of it. `penpot-cli stop` ends it now |

### Libraries in Rust

A program in Rust (`native/update`) takes the changes of a library in a file, and the new values of its tokens, in seconds. Another one (`native/save`) downloads the files,
saves them and does `undo`, with the same rules as any other write: the guard, a version of before, the look back, and all the files or none. So `update` and `undo` start no program that stays
in memory, and the two in Rust never work at the same time: 13 files of 820 MB of data, all together, took less than 1 GB in all.

How each file is laid out is looked at in Rust before it is saved. With `update --double-check` the engine of Penpot looks at it too: it opens the files whole, so it takes some GB and much longer.

What it does not know how to do fails, and it is not given to another engine behind your back: that is how it is known what is left to mend. Nothing of the job is saved, in any
file, also with `--independent`, and all the files that stopped it are said at once, with the layer or the component and the reason. So it is when the program is not there, is of another build or
breaks. The end says where to report it and the same command for the other engine, ready to be copied:

```
The Rust engine has to learn this. Report it: https://github.com/JavierSegoviaCordoba/penpot-cli/issues
Meanwhile, the slow way does it: penpot-cli update Shop --engine page
```

`--engine page`, in `status` and in every command that writes, is the way of before there was a program in Rust: a page of Penpot in a process for each file.
`PENPOT_CLI_ENGINE=page` says it for every command. The other changes, as `do` or `text`, are always done by a page; a file of a job that takes a library and is changed too has its library from Rust and
the rest from the page.

`npm run build` makes the two programs if there is a [Rust](https://rustup.rs) of the version in `native/update/Cargo.toml` or newer, and `npm run build:native` makes only them.

Its result is the one of the page, number by number, with what the page itself does not repeat left out: see [docs/engine.md](docs/engine.md).

## Memory

`update` and `undo` take less than 1 GB in all, see [above](#libraries-in-rust): as many files at once as fit there, or in less if the computer has less free.

With any other command a big file takes some GB while it is looked at or changed. The program regulates itself: each file is a process of its own, and one starts only when the memory
that is free at that moment has room for it, with some left for the other programs. It remembers on the disk of the user how much each file took. A process that has no memory
is run again with half of the others beside it, and at last alone: nothing is written to the server there, so it can be repeated. Only when one does not fit even
alone does the command end, and it says how much it needs and how much there is. A piece with a `script` is not repeated by itself, as it may have sent pictures.

In a job of more than six files, each one that is done is looked at, made ready to be sent and left on the disk of the user until it is its turn to be saved, and no more than some are worked
out at once: what it takes in memory is that of the biggest ones, and not of all.

## Downloaded files

A file is downloaded once and kept on the disk of the user, compressed. Before each use the server is asked, in a request of some KB, which number of change the
file has now: only if it is that one, with the same name and the same version of Penpot, is it taken from the disk. What is damaged, half written or older than a day
is downloaded again, and the ones used longest ago go when there is no more room. Only the design is there, nothing of the account, and `penpot-cli logout` deletes it. After a write the
server is still read back.

## For AI agents

[`skills/penpot-cli`](skills/penpot-cli/SKILL.md) is a plain [Agent Skill](https://agentskills.io) about using the program and making its extensions, that people
can read as a guide too. Copy or link its folder where your agent reads its skills. [AGENTS.md](AGENTS.md) is for changing this project.

## What has not been tried

It was made on Windows, against a Penpot of its own in Docker. Not tried: Penpot's own cloud (design.penpot.app), a server with other limits or with
file validation on, and macOS. On Linux its tests are right, and nobody has used it there yet.

## Work on it

`npm test` needs no server. `npm run test:server` makes a project of its own in the server of `login`, tries every kind of write there and deletes it
(`PENPOT_CLI_PROOF_NAME` changes the start of that project's name), and `npm run test:temporary` does it in a Penpot that it starts in Docker and takes down.
A new Penpot opens a pull request by itself, checked and with what there is to read. `npm run changes` says what a newer Penpot changes in what this program takes from it, and
[`skills/penpot-update`](skills/penpot-update/SKILL.md) how to go to it. [CHANGELOG](CHANGELOG.md).

[MPL 2.0](LICENSE.txt). What comes from Penpot and from others is in [NOTICE](NOTICE).
