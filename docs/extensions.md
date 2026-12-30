# Extensions

A plugin of Penpot keeps its data in the file, as text that only the plugin understands. penpot-cli knows nothing of any plugin. An extension is the
part that the plugin brings: what its data means, its own faults and its own commands.

```sh
penpot-cli extension add https://plugin.example.com/manifest.json   # the address that Penpot asks for to install the plugin
penpot-cli extension                                                # the ones that there are
penpot-cli extension update                                         # all of them, or one by its name
penpot-cli extension remove notes                                   # what the plugin keeps in the files stays
```

The extension is one file, `penpot-cli.js`, beside the `manifest.json` of its plugin. A folder of this computer that has it does too.

**It is a program that runs with your permissions**, as any other that you install: add only the ones that you trust. It comes through `https`, or from this
same computer. What is added is a copy, that does not change until you say `update`, and one that was changed by hand does not run.

## What it adds

| | |
|---|---|
| Commands | `penpot-cli notes add "Shop/Screens" "Pay now" "Ask Jane"`. `penpot-cli notes` says which ones there are |
| Rules | Their faults come out in `penpot-cli fixes`, and `fix` writes them. `--from notes`, only those |
| A look at its data | `do`, `run` and `resume` refuse a value that its plugin would not understand, and nothing is written. `script` is not looked at |
| Translations | `picture --language es` paints the boards with the words that the extension gives |
| Marks | The keys that tell an open window of the plugin that something changed. They go with each write, and with `undo` |

## How it is made

`penpot-cli.js` is one piece of code for Node, that can only import what Node has. It has an object as its default export:

```js
export default {
  api: 1,
  name: 'notes',
  version: '1.0.0',
  summary: 'Notes in the layers',

  data: {
    namespace: 'notes', // the one of `setSharedPluginData`
    // Why a value is not right, or nothing. `in` is layer, page, component or file.
    check: ({ in: place, id, key, value }) => (key === 'note' && value.length > 200 ? 'it is too long' : null),
    marks: () => ({ revision: String(Date.now()) }),
  },

  // What the rules and the commands get of a file. `page` runs code inside Penpot, as `script`, and never writes.
  read: ({ file, page }) => page(`
    return penpot.currentFile.pages.flatMap(({ name, root }) => root.children.map(x => ({
      page: name, id: x.id, name: x.name, note: x.getSharedPluginData('notes', 'note') ?? '',
    })));
  `),

  // Only if the plugin keeps translations, for `picture --language`.
  translations: {
    languages: layers => ['en', 'es'], // the ones of what `read` gave
    texts: (layers, language) => [
      // The look of each run is the one of the letter of the design in the place `like`, that counts the end of a paragraph as one letter.
      { id: '3f1c…', runs: [{ text: 'Pagar ', like: 0 }, { text: 'ahora', like: 4 }] },
      { id: '40cb…', left: 'without a translation' }, // why it stays as it is
    ],
  },

  rules: [{
    id: 'spaces',
    summary: 'A note that begins or ends with spaces',
    find: layers => layers.filter(x => x.note !== x.note.trim()).map(x => ({
      layer: { id: x.id, name: x.name, path: x.name, page: x.page },
      problem: 'The note has spaces around it',
      autoFix: { label: 'Take them away', ops: [{ op: 'plugin-data', id: x.id, namespace: 'notes', key: 'note', value: x.note.trim() }] },
    })),
  }],

  commands: {
    add: {
      args: '<file> <layer> <words>',
      summary: 'a note in a layer',
      writes: true, // it has `--dry`, `--allow` and `--page`
      options: { urgent: ['', 'says that it cannot wait'] }, // a value in the first place, as 'name', makes it take one
      async run(c, [name, of, words]) {
        const file = await c.file(name), id = await c.layer(file, of);
        return c.write(file, [{ op: 'plugin-data', id, namespace: 'notes', key: 'note', value: c.options.urgent ? `! ${words}` : words }]);
      },
    },
  },
};
```

Only `api`, `name`, `version` and `summary` are always needed.

### A fault

| | |
|---|---|
| `layer` | `{ id, name, path, page }`. If it is not about a layer, `about` says what: a key, a language |
| `problem` | What is wrong |
| `autoFix` | `{ label, ops }`, when there is **one right answer and nothing is lost**. `penpot-cli fix` writes it without asking |
| `proposals` | A list of `{ label, ops }`, when a person has to choose. `penpot-cli fix --only <id>:2` writes the second one |

Without `autoFix` nor `proposals` it is for a person. `ops` are [operations](operations.md) of penpot-cli, any of them. When `read` gives nothing, the
file has nothing of the plugin and the rules are not asked.

### What a command has

| | |
|---|---|
| `c.file(name)`, `c.layer(file, name)` | the id, from what a person writes |
| `c.read(file)` | what `read` gives |
| `c.page(file, code)` | code inside Penpot, that only reads |
| `c.write(file, ops)` | all the operations or none; `undo` puts them back. It gives the exit code, that `run` gives too |
| `c.say(text)`, `c.table(rows)` | what is said |
| `c.answer(value)` | what a program gets with [`--json`](json.md#in-an-extension); without it, nothing happens |
| `c.refuse(message, lines)` | ends without writing |
| `c.options`, `c.dry`, `c.json` | what was asked |
