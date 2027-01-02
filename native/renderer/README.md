# The renderer of Penpot, without a browser

Runs `render-wasm`, the renderer that the page of Penpot uses, from Rust with [wasmtime](https://wasmtime.dev). It is not another renderer: it is the same
WebAssembly, asked in the same order, so a board is laid out and a text is measured with the same numbers as in the page. It paints nothing.

| Module | What it does |
|---|---|
| `module` | The code of the renderer, compiled once and kept in a file |
| `glue` | The real names of what the renderer takes and gives, that its build makes short |
| `host` | What the renderer asks of who runs it. What is only for painting answers nothing |
| `renderer` | A renderer that runs: its functions by their names, and its memory |
| `fonts` | Which fonts the texts of a page need. It asks nothing to a server: who calls gives the files |
| `page` | A page of the engine in the renderer: `Stage` gives the layers, measures the texts, lays out the boards and says where each line is |
| `booleans` | The lines of the booleans, from a renderer that is only for them |
| `tape` | Every call that a program in Node made to the renderer, to play it here |

## How to use it

`npm run build`, in the repository, makes `build/native/renderer`: the renderer of Penpot with its exceptions in the final form of WebAssembly, and the list of
the fonts of Google.

```rust
let catalog = Catalog::read(&google_fonts, &fonts_of_the_team)?;
let code = Code::open(folder, &folder.join("compiled"))?;
let mut stage = Stage::new(&code, &catalog)?;
stage.add_fonts(&[&objects], |_, source| read_font(source))?;
stage.load(&objects)?;
let moved = stage.lay_out(&[(board, Ask::LayOut)], Rounding::WholePoints)?;
```

- **The first start compiles the renderer**, that takes about a second. The next ones read it from `compiled`. It is machine code, so that folder has to be one
  that only its user writes in.
- **`load` or `update`**: `update` gives only the layers that changed, and it is for the same layers in the same places. When one is added, goes away or moves to
  another parent, use `load`. With `update` nothing fails, but the new layers are not laid out and their texts have no lines.
- **`lay_out` changes nothing**: it says how each layer moves. Who calls changes the layers and gives them again.
- **A font that is missing is an error.** With another one the text would have another size, and nobody would know.
- The renderer counts with 32 bits, so a box of 143 comes back as 142.99998. `lay_out` gives it as it is, as the page keeps it. Only `lay_out_page` writes the whole
  number, as the program does when a hair of width breaks a paragraph into another line.

## Against Penpot

```sh
cargo test --release    # tapes and pages with invented shapes; it needs `npm run build`
```

- `tests/tapes`: every answer that Node got from the renderer, byte by byte.
- `tests/page`: what this crate gives to the renderer, against what the program with the code of Penpot gives for the same page, and the lines of the booleans,
  against the ones of the page of Penpot. `PENPOT_DESIGN` and `PENPOT_BOOLEANS` take other recorded cases.

`node/` writes what the tests compare with:

```sh
node node/proof.mjs <folder of render-wasm.js> <new folder> <font> [<weight>]    # tapes of invented scenes
node --expose-gc node/play.mjs <folder of render-wasm.js> <tape>                 # the same tape in Node, to compare the time
penpot-renderer <build/native/renderer> <tape>...                                # and here: what is different, the time and the memory
node node/design.mjs <head> <new folder> [<boards>] [no-booleans]                # an invented design for `penpot-cli check --design`
node node/transit.mjs <design.json> <page.transit>                               # its page, as the engine reads it
```

The fonts and the WebAssembly are not in the repository, and neither is any design of a person.

## Where it comes from

`page`, `fonts` and `glue` are derived from [Penpot](https://github.com/penpot/penpot), under the MPL 2.0: `render-wasm`, `app.render-wasm.api`,
`app.common.render-wasm` and `app.common.fonts`. Each file says which part it follows. When Penpot changes there, the tapes and the pages are recorded again and
what is not equal is mended here.
