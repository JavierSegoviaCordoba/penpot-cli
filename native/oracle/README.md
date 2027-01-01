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
```

The cases are not in the repository: they are written again, always with the same bytes. A case of a real file is private and never goes here.
