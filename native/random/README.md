# The same invented things for Penpot and for the engine

Calls the functions of Penpot in Node with random invented arguments, calls the ones of [`native/engine`](../engine) with the same arguments, and compares the
answers: types, values and order of the keys. The [oracle](../oracle) compares whole syncs; this compares one function at a time, with many more odd values.

It needs `npm install` and `npm run build` in the repository, that bring the source of Penpot, Java 21 and Rust.

```sh
node build.mjs                      # compiles the functions of Penpot into build/program
node run.mjs assets                 # 1,000 rounds with each of the seeds 1 to 4
node run.mjs assets 2500 5 6 7 8    # other rounds and seeds; a seed always gives the same things
node run.mjs applied                # what a copy says that was touched when a layer gets other tokens
node run.mjs geometry               # moving and resizing layers, and the constraints of what is inside
node run.mjs layout                 # boards with a flex layout or a grid, one inside of another, when some of their layers change
node run.mjs cells                  # the cells of a grid when its columns, its rows, its cells and its layers change
node run.mjs lines                  # the lines of a path, as bytes and as the list that files had before
node run.mjs boolean                # the outline of booleans, and the sine and the cosine that turn them
```

It ends with an error if an answer is different, and shows the first one of each function.

| Column | |
|---|---|
| equal | The same answer |
| both fail | Penpot throws, or does not end in five seconds, and the engine refuses |
| refused | Penpot answers and the engine refuses, with the reasons below the table |
| no number | The engine refuses, and the answer of Penpot has a number that is not one, which would leave the layer without a place |
| not seen | Penpot throws and the engine answers: a fault |
| different | Another answer: a fault |

The program of Penpot runs with `cube-root.mjs`, which gives `Math.pow(x, 1 / 3)` its nearest number, as the engine does. Node leaves that
power to its C library, which has another last bit two or three times in ten thousand. Without the file, 4 cuts and no outline of 1,200 are
different.

## Another group

- `src/penpot_random/<group>.cljs`: the functions by name, and `ask`, that gives `[name arguments]` of one round. It is added to `groups` in `main.cljs`.
- `compare/src/<group>.rs`: the same names with the functions of the engine. It is added to `ask` in `main.rs`.

Half of the questions lose the keys that begin with `zz-` after they are read: that leaves small maps of the type of the big ones, which
ClojureScript walks and compares in another way.
