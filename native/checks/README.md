# The checks of an update

What the program does after Penpot's own sync of a library: it keeps what a copy said, refuses anything that nobody asked for, and looks at whether the changes
give the same file. Each check is the one of `src/penpot_cli`, with the same words in each fault. Which ones are ported: [PLAN.md](PLAN.md).

| Module | What it answers |
|---|---|
| `guard` | What a write does that nobody asked for, and why it is refused |
| `verify` | The layers of a copy that are not as their component, and the values that are not the ones of their tokens |
| `keep` | What each layer that the sync changed has to be again |
| `same` | What a page has and its changes do not give |
| `design` | The layer that another one follows, its component, the place of a swapped piece |
| `marks` | What a design leaves free: `@own` in its names, and its rules |
| `plain` | Values as the program writes, tidies and compares them |

Nothing here changes a file, writes to Penpot or needs the renderer. A file that cannot be understood is an error, and never a file without faults.

## Against the program in ClojureScript

The recorder is that program: it makes each case, calls its own checks over it and writes the question and the answers in one document of transit. The test asks
the same here. It needs `npm install` and `npm run build` in the repository, and Java 21 to compile.

```sh
node recorder/build.mjs                                                     # compiles the recorder into build/recorder
node --max-old-space-size=2500 build/recorder/recorder.js build/cases 30    # writes the cases again: 30 random ones of each small case
cargo test --release --test recorded -- --nocapture                         # every case here, with how many are equal in each check
```

`PENPOT_CHECKS_CASES=<folder>` takes the cases of another folder, and fails when it has none. Without it and without cases the test says that it compared nothing.

- `tested/`: what the tests of the program look at.
- `broken/`: a good file with one thing broken on purpose, for each kind of fault. The recorder refuses a case that does not have the fault it was made for.
- `mixed/`: the small cases of the oracle after their sync, broken in several places at random, always in the same ones.

Each one of the first two is there twice: with the layers that nothing touched shared with the file as it was, and with all of them read apart. The guard does not
look at a layer that is the same thing in memory. The test also fails when no case has one of the kinds of fault.

The cases are not in the repository, and a case of a real file is private and never goes here.

## Libraries are kept once

Of a library as it was, the guard asks only for one thing: whether the layer of a component had another size. `guard::Reading` reads the old files one after
another and keeps the sizes that are not the ones of now, so each old file is forgotten before the next one is read.
