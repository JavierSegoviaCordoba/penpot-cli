# Jobs: `penpot-cli run <job.json>`

A job is a list of pieces, of one file or of several. Everything is worked out first and saved together: if one piece cannot be done, nothing is written.

```json
{
  "name": "new pay button",
  "allow": ["texts"],
  "verify": true,
  "pieces": [
    { "piece": "button", "file": "Shop/Library", "do": "ops", "ops": [{ "op": "set", "id": "3f1c...", "corners": 12 }] },
    { "piece": "checkout", "file": "Shop/Screens", "pieces": [
      { "piece": "title", "do": "edit", "edits": [{ "id": "9a40...", "text": "Pay" }] },
      { "piece": "copies", "do": "reset", "resets": "odd" }
    ] }
  ]
}
```

A piece with `pieces` gives them its `file` and its `allow`. A name of one piece (`"as": "$row"`) can be used in the next ones. `ops`, `edits` and `resets`
can also be the name of a `.json` file beside the job, and `code` of a `script` its `from`. A piece with nothing to do (`"ops": []`) is refused.

| `do` | fields |
|---|---|
| `ops` | `ops`: a list of [operations](operations.md) |
| `edit` | `edits`: `[{"id", "text", "hidden", "width", "height", "tokens"}]` |
| `reset` | `resets`: ids of copies, or `"odd"`, the ones that `check` finds; `keep`: what a person wrote by hand and stays: a list of `text`, `name`, `hidden`, or `true` for the three; without it nothing stays |
| `switch` | `id`, `values` `{"State": "Hover"}` |
| `swap` | `id`, `component`, `values` |
| `themes` | `themes` |
| `mend` | `pages` |
| `update` | the file takes what its libraries have new, as the page's "Update" does. `keep`: `text`, `component`, `hidden`, what a person chose in a copy and goes to the new component; `all`: also the libraries that the file says it has taken; `follow`: the copies take the size and tokens of the layers that they follow |
| `accept` | `library`: only that library's changes |
| `script` | `code`: JavaScript inside the page, as [`script`](operations.md#script) |

`verify`: `true` looks at the files after the work and says the faults (a job that is saved and has faults ends `SAVED BUT NOT RIGHT`), `"must"` writes nothing if there is one, `false` does not look.

When a piece changes a library, the files that use it come into the job by themselves, and their pieces are in the answer as `File: update` (`"own": true`). A file that is behind its library, and that the job does not update, is refused.

## What a job may do besides

`allow` is a list of what may happen although nobody asked for it, in the job or in one piece: `texts`, `tokens`, `layers`, `order`, `components`, `names`,
`hidden`, `sizes`, `outside`, `content`, `links`. Better the narrow ones: `"layers:Old banner"` lets go only the layers with that name and what is inside, and
`"content:Sample text"` only that text when another component takes the place.

## Big files

What is bigger than 24 MB is saved in parts of whole boards, and a board that is bigger by its sections: Penpot's own Valkey cuts off its listeners above 32 MB.
`PENPOT_CLI_MB` changes that size. It only says where to cut: what cannot be cut goes whole, as Penpot's own page
would send it, and only the server can refuse it. If one part fails, all of them go back. Set them before the first command, or after `penpot-cli stop`.

## When a piece is wrong

All the pieces are tried, so the answer names every bad one and its reason, and the job is kept. `resume` runs it again with only that changed:

```sh
penpot-cli resume 20260102-101500-ab12 --fix fix.json
penpot-cli resume 20260102-101500-ab12 --without "checkout/copies"
```

```json
{ "checkout/title": { "edits": { "1": { "id": "9a40...", "text": "Pay now" } } }, "checkout/copies": null }
```

In `ops` and `edits`, `{"3": {...}}` changes the third one and `{"3": null}` takes it out. `null` leaves the whole piece out.

`penpot-cli history` lists the jobs and `penpot-cli undo <job>` puts back all the files of one. Changes that somebody made after, in other places, stay.
