# What a program reads: `--json`

With `--json` a command prints one JSON and nothing else, also when it fails. What it does meanwhile goes to the error output. The text for people can
change any day; this cannot without saying it.

```json
{
  "format": 1,
  "command": { "type": "fix" },
  "outcome": {
    "type": "saved",
    "job": "20270102-101500-fix",
    "files": [{ "id": "3f1c...", "name": "Library", "revision": 42, "version": { "type": "kept", "id": "9a2b..." }, "parts": 1 }],
    "fixed": ["button-label-color"], "left": [], "pieces": [], "checks": [], "names": {}, "returned": [], "notes": []
  }
}
```

- **`format`** goes up when a change breaks who reads it: a field that goes away or means another thing, or a new `type`. Look at it first, before asking for
  anything that writes. A new command, or a new field, does not make it go up.
- **`type`** says which one of several things it is, and each one has only its fields. It is the one that kotlinx.serialization reads by default, so
  each `type` is a class of a sealed one.
- **Nothing is null and no field is missing**: a list can be empty, and so can a text.
- **No list is cut.**
- The [exit codes](../README.md) are the same with it and without it.

`command` is `{ "type": "<command>" }`. A command of an [extension](extensions.md) is `{ "type": "extension", "name": "notes", "command": "add" }`.

## The pieces

| | |
|---|---|
| file | `{ id, name }` |
| error | `{ message, problems: [text] }` |
| version, as the file was before a write | `kept` `{ id }`, or `earlier`: a small change just after another one has the version of that one |
| combination, the themes of a picture | `chosen` `{ themes: [{ group, name }] }`, with every group that has one on, or `as-saved`. A theme without a group has `""` |
| not looked at | `{ file, why }` |

## What writes

`fix`, `undo`, `run`, `resume`, `update`, `do`, `script`, `text`, `restore` and every other one that changes what a file has inside:

| `type` | | Fields |
|---|---|---|
| `saved` | Written, read back and equal | `job`, `files`, the details, `notes` |
| `partly-saved` | With `--independent`: some pieces were left out | the same, and `leftOut: [{ piece, why }]` |
| `nothing-to-change` | It was so already | the details, `leftOut` |
| `dry-run` | With `--dry`: it can be written | `files`, the details, `leftOut` |
| `would-be-refused` | With `--dry`: it cannot | `pieces`, `checks`, `error` |
| `nothing-written` | It failed before writing | `error` |
| `job-not-written` | The same, and `resume` can run the job again | `job`, `pieces`, `checks`, `error` |
| `rolled-back` | It failed, and every file is as it was | `job`, `error` |
| `rollback-failed` | It failed, and some file is not as it was. `undo` with its `job` | `job`, `error` |
| `not-known` | It failed, and nobody knows how it ended. Look at the file | `error` |

The details:

| | |
|---|---|
| `files` | file, `revision`, `version` and `parts`, in how many it was sent. In a `dry-run`, only the file |
| `fixed`, `left` | The ids of the faults that `fix` wrote, and of the ones that a person has to choose |
| `pieces` | `{ name, do, automatic, end }`. `end` is `good`, `bad` `{ why, problems }` or `not-tried` `{ why }`. One that is `automatic` comes with another one. One that took libraries has `engine`: `rust`, or `page` with `why` the program in Rust did not do it; nothing when a page was asked for |
| `checks` | How each file looks after it: `{ file, right, faults, moved, resized }` |
| `names` | The ids of the layers that `do` gave a name with `as` |
| `returned` | What a `script` returned, or nothing |

`create`, `rename`, `publish`, `unpublish`, `link`, `unlink`, `export`, `save` and `tag` only ask the server for something, and `undo` does not know them. They answer
`done`, `dry-run`, `nothing-written`, `rolled-back`, `rollback-failed` or `not-known`; the last four with their `error`.

`done` is `{ files: [id], versions: [id], paths: [path], said: [text] }`. `login`, `logout`, `start`, `stop`, `fonts` and `extension add` answer it too, with what a person
reads in `said`.

## What only looks

They answer `complete` with what they found, or `failed` with its `error`. When something could not be looked at, it is `partial` and not `complete`, and
`notLooked` says what: an empty list in a `complete` is the only one that means that there is nothing.

| Command | |
|---|---|
| `version` | `version`, the one of penpot-cli, and `penpot`, the one that it writes in. It needs no account nor server, so a program can look at `format` with it before asking for a write. One of before the formats does not have it |
| `fixes` | `faults`, below. `faults.json`, that `--out` leaves, is this same answer |
| `picture` | `pictures`, below |
| `check` | `file` and `faults`: `own-value` and `token-value` `{ page, layer: { id, path }, attribute, message }`, and `out-of-place` `{ page, layer, moved, resized }` |
| `status` | `files`, only the ones that are behind: `{ file, project, libraries: [file], layers: [{ page, layer, attributes }] }` |
| `diff` | `surprises` and `expected`: boards that are `changed` `{ before, after, pixels, share, most, box, layers, unexpected, incomplete }`, `added` or `removed` `{ picture }`, all with `file`, `page`, `board` and `why`. Without `--expect` all are surprises. Also `files`, `boards`, `painted`, `equal`, `hidden`, `others`, `rules`, `components` and `notes` |
| `files` | `files`: `{ id, name, team, project, library }` |
| `find` | `layers`: `{ id, page, path, type, text, hidden }` |
| `tree` | `layers`: `{ page, layer }`. What a layer has inside is `shown` `{ layers }` or `not-shown` `{ count }`, and its `component` is `none`, `main` or `copy` |
| `layer` | `layers`, as Penpot keeps them: what is in them is of Penpot, and it changes with it |
| `components` | `components`: `{ id, name, variant, library, main, copies, annotation }`. `library` is `""` for the ones of the file |
| `tokens` | `tokens`: `{ set, name, type, value }`, with a `value` that is `resolved` `{ written, now }` or `unresolved` `{ written, why }`; and `themes`: `{ group, name, sets }` |
| `versions` | `versions`: `{ id, at, revision, name }` |
| `history` | `jobs`: `{ id, name, at, end, files, pieces, checks }`. `end` is `saved`, `undone` `{ by }`, `writing`, `nothing-to-change`, `nothing-written`, `rolled-back`, `rollback-failed` or `not-known`, the last four with `why` |
| `extension` | `extensions`: `{ name, version, from, summary }` |

### A fault

`{ id, from, file, page, layer: { id, path }, kind, problem, repair }`. `from` is `penpot-cli` or the extension that found it.

`problem` is for people. `kind` says the same to a program, which never has to look for words in it:

| `type` | | Fields |
|---|---|---|
| `without-token` | A colour or a number by hand, in a design that has tokens for it | `property` |
| `token-value` | The value is not the one of its token | `property` |
| `lost-token` | A copy lost the token of its component | `property` |
| `own-value` | A copy has a value that its component does not have | `property` |
| `line-width` | The lines of a drawing did not go with its size | |
| `out-of-box` | A drawing is out of its box | |
| `lost-piece` | The component of a copy does not have this piece anymore | |
| `no-theme` | No theme is on, so the values of the tokens of the file were not looked at | |
| `rule` | The rule of an extension | `rule` |

`property` is as a person says it: `color`, `line-color`, `width`, `height`, `gap`, `padding`, `margin`, `corners`, or the name that Penpot gives to it.

`repair`:

| `type` | | Fields |
|---|---|---|
| `sure` | `fix` writes it | `fix`, `pictures` |
| `proposed` | `fix --only <id>` writes it: a person says if it is right | `fix`, `pictures` |
| `choice` | One of several, with the id of that one | `options: [{ id, fix, pictures }]`, `discarded: [{ id, fix, why }]` |
| `impossible` | It was tried, and Penpot does not take it | `fix`, `why` |
| `by-hand` | For a person | |

`pictures` are `{ combination, before, after }`, and there are none without `--out`.

### A picture

`{ board: { id, name }, combination, path, layers }`. With `--layers`, `layers` has the box of each one in pixels of the picture:
`{ id, name, type, x, y, width, height, text, stroke }`.

It is `partial`, with exit code 6, when a picture is not whole, and `problems` says why: `token-without-value` `{ combination, token, why }` or `not-painted` `{ board, why }`.
`untranslated` and `unfit` are of `--language`.

### Several themes at the same time

A design has the groups of themes that it wants, as `Mode`, `Brand` or `Density`, and one theme of each group is on. `--themes themes.json` has a list of
combinations, and there is a picture for each one:

```json
[
  [{ "group": "Mode", "name": "Light" }, { "group": "Brand", "name": "Blue" }],
  [{ "group": "Mode", "name": "Dark" }, { "group": "Brand", "name": "Blue" }]
]
```

The order inside one does not matter. Two themes of the same group are refused, and so is one that does not exist. A group that is not said stays as the file
has it: a program should say all of them. By hand, `--theme "Mode/Dark" --theme "Brand/Blue"` is one picture with both.

## In an extension

`c.write` answers as any other write. `c.answer(value)` gives a program anything else, as `{ "type": "answered", "value": ... }`. What was only said with `c.say` comes in a `done`.
