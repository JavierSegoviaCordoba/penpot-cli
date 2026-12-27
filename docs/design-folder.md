# A design in a folder: `--design <folder>`

`files`, `find`, `tree`, `layer`, `components`, `tokens`, `check`, `picture` and `fixes` can read files that were downloaded before. Nothing is asked to a server
then, and no account is needed. Files go by the name that `files.json` gives them, without a project.

```sh
penpot-cli tree library --design build/design
penpot-cli picture library "button / primary" --design build/design --out pictures
penpot-cli fixes --design build/design --out analysis
```

## What the folder has

| | |
|---|---|
| `files.json` | `[{"id": "3f1c...", "name": "library", "file": "library.json"}]`; the name is the one used in the commands |
| one JSON for each file | the answer of `get-file` of Penpot with `Accept: application/json`, as it comes |
| `images/` | the pictures of the fills, each one with its id as its name: `images/9a40....png`. Only `picture` and `fixes --out` need them |
| `fonts/` | the fonts of the files. `penpot-cli fonts <folder>` brings them from the server, with the ones that somebody has uploaded |

## What that JSON does not have

- Which sets of tokens are on: it has their ids, but not which set each id is. They are the ones of the themes that are on. If somebody turned on a set by
  hand, out of the themes, the program says so and stops.
- Which libraries a file has linked and does not use. `"libraries": ["<id>", ...]` in its line of `files.json` says it; without it only `components` changes, that
  does not list the ones of those libraries.
- When a file took what its libraries have new. It is read as if it had taken all; `status` needs the server.
- The namespace of the data of plugins, and the ids and dates of the tokens. No command shows them, except the data of plugins in `layer`.

## Mending what was looked at

`fixes --out <folder>` leaves `faults.json` (and with no `--out` it only says them; `--json` gives the same list). Exit code 5 if there is any fault: it is an answer, not an error.

```json
[{ "id": "button-primary-corners", "file": "library", "page": "Page 1", "layer": "button / primary", "layer-id": "3f1c...",
   "problem": "The value is not the one of its token: r1 is 3, its token radius.md is 8", "fix": "Use radius.md", "before": "...png", "after": "...png" },
 { "id": "button-primary-color", "file": "library", "page": "Page 1", "layer": "button / primary", "layer-id": "3f1c...",
   "problem": "Colour #AA3300 without a token", "fix": "Use color.brand", "ask": true, "before": "...png", "after": "...png" }]
```

- `fix` is `null` (or not there) when a person has to decide; `why` says it when there is a fix that Penpot would not take.
- `"ask": true` is a fix that only an equal value proposes: the colour of a layer by hand is the colour of one token, and that may be by chance. It keeps its
  fix, and its `before` and `after`, so that a person can look; `fix` does not write it unless it is named with `--only`.
- `"proposals": [{ "id": "...:1", "fix": "..." }]` are the answers that the rule of an [extension](extensions.md) leaves for a person, and `from` is that extension.
- With several themes, `before` and `after` have a picture for each one.
- When several faults would have the same id, each takes the end of the id of its layer: `button-primary-color-40cbdd`, that is always accepted too.
  The short one is then refused: it says which faults it could be.

```sh
penpot-cli fix library --design build/design                    # the faults with one right answer, in all of them or none
penpot-cli fix library --design build/design --only button-primary-color     # the one that was asked
penpot-cli fix library --dry                                    # what it would write
penpot-cli undo                                                 # puts back the last write
```

`fix` looks for the faults again **on the server** and writes the fixes: the ones without `ask`, or only the ones of `--only <id,id>`. Without `--only` it says how many
`ask` fixes it left and how to write them. With several files it is one job: if the server refuses one, none stays. If a file of the folder has changed on the
server since it was downloaded, or a fix would leave more faults than the file has now, nothing is written.

`penpot-cli tag <name> <file...>` (or `--design <folder>` for all its files) saves a version with that name in all the files or in none, and refuses a name that one of
them already has. `penpot-cli fonts <folder>` brings to the folder the fonts of its files, for `picture`.
