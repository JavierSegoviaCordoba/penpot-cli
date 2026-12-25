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
can also be the name of a `.json` file beside the job.

| `do` | fields |
|---|---|
| `ops` | `ops`: a list of [operations](operations.md) |
| `edit` | `edits`: `[{"id", "text", "hidden", "width", "height", "tokens"}]` |
| `reset` | `resets`: ids of copies, copies with their [content](#the-content-of-a-copy), or `"odd"`; `keep`: `"none"` takes also their content back |
| `switch` | `id`, `values` `{"State": "Hover"}` |
| `swap` | `id`, `component`, `values` |
| `themes` | `themes` |
| `mend` | `pages` |
| `update` | nothing: the file takes what its libraries have new |

`verify`: `true` looks at the files after the work and says the faults, `"must"` writes nothing if there is one, `false` does not look.

## The content of a copy

`reset` can also say what a copy has inside, by the names that the layers have in the component:

```json
{ "id": "7c2e...", "content": [
  { "layer": "Header > Title", "text": "Pay" },
  { "layer": ["Rows", ["Row", 2], "Label"], "text": "Total" },
  { "layer": "Button", "values": { "State": "Disabled" } },
  { "layer": "Icon", "component": "Icons / Card" }
] }
```

The second way is for names that are repeated: the second `Row`. Each line takes `text`, `hidden`, `name`, `values` (another variant), `component` (another
component, with its `values`), `width` (a number or a token), `height` and `width-mode` (`fill`, `auto` or `fix`).

## What a job may do besides

`allow` is a list of what may happen although nobody asked for it, in the job or in one piece: `texts`, `tokens`, `layers`, `order`, `components`, `names`,
`hidden`, `sizes`, `outside`, `content`, `links`. Better the narrow ones: `"layers:Old banner"` lets go only the layers with that name and what is inside, and
`"content:Sample text"` only that text when another component takes the place.

## Big files

What is bigger than 8 MB is saved in parts of whole boards. `PENPOT_CLI_MB` changes that size. A board is never cut: one that is bigger goes alone, up to
16 MB (`PENPOT_CLI_MAX_MB`), and above that nothing is written. Set them before the first command, or after `penpot-cli stop`.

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
