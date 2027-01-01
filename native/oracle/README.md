# The oracle of the library sync

Says whether another engine does what Penpot does when a file takes the update of a library. It has the cases, the recorder, that runs Penpot's own shared
code over them, and the comparer. What a case is and what is equal: [FORMAT.md](FORMAT.md).

It needs `npm install` and `npm run build` in the repository, that bring the source of Penpot, and Java 21 to compile.

```sh
node build.mjs                                              # compiles the oracle and its tests into build/program
node build/program/tests.js                                 # the tests
node build/program/oracle.js small build/cases              # writes the small invented cases with the answer of Penpot; with a name, only the ones that have it
node build/program/oracle.js record <folder>                # the answer of Penpot to the cases of a folder, and how long it took
node build/program/oracle.js compare <cases> [answers]      # `actual.transit` of each case against its `expected.transit`; 0 if all are equal
node build/program/oracle.js files <before> <expected> <actual>   # whole files `*.transit` as the server gives them, after a job; 0 if all are equal
node build/program/oracle.js tokens-file <folder>          # an invented file whose layers do not have the values of its tokens, with guides; for the page process
node build/program/oracle.js links <folder>                # the other files that the layers of a case name
node build/program/oracle.js heard <one page process>      # is the sync that the real page sent the same as the pure one over the same files?
node build/program/oracle.js replay <page processes> <before> <out>   # the files that the page ended with
node build/page/still.js <before> <page> <out>             # and what the program does to them before it sends them
```

`files` leaves out only what the server or the clock writes: `:revn`, `:vern` and `:modified-at` of the file, and the `:modified-at` of a component, a token, its set
and its theme when both have one. It says each time which ones were different.

`page/` is the page process of the program as it is, heard: it leaves every commit of the page in its order with what made it, what it was asked, the answers of
the server, and the time and the memory of each part. `node page/build.mjs` compiles it into build/page/heard.js, and the program uses it with
`PENPOT_CLI_WORKER=<heard.js> PENPOT_ORACLE_RECORD=<folder>`.

The cases are not in the repository: they are written again, always with the same bytes. A case of a real file is private and never goes here.
