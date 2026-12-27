---
name: penpot-update
description: How to bring penpot-cli to a newer version of Penpot. Read it when a new Penpot is released, when `npm run changes` ends with exit code 5, when the program refuses a server because of its version, before changing anything in scripts/penpot, and before writing here a function that does what one of Penpot does.
---

# Bringing penpot-cli to a newer Penpot

The program runs Penpot's own code at one version. That code is never kept here nor changed: the build downloads it. So an update is a new version number and
whatever Penpot did differently in the places that this program touches.

## 1. What changed

```sh
npm run changes                       # the newest release against the version that is used
npm run changes -- --to 2.21.0-RC1    # a candidate, a branch or a commit, to know it before
npm run --silent changes -- --json    # the same, for programs
```

| Exit code | |
|---|---|
| 0 | Nothing to do |
| 5 | There is something, and it is said. A newer release is always something |
| 1 | It could not be known: no network, or a version that does not exist |

It writes nothing in the repository; what it downloads goes to `build/changes`. Each finding is `changed`, `renamed`, `moved` (another file), `gone`, `new`,
`missing` or `unknown` (a list of ours names something that the pinned version does not have either: mend the list).

If it says that the image is not published, wait: there is no renderer of that version yet.

## 2. Adapt

Do it in a branch, in this order. To read a form in both versions, open the two folders of `build/changes`, or `git diff --no-index` between them.

| Section | Where | What to do |
|---|---|---|
| | `scripts/penpot/pins.mjs` | the new `version`, `commit` and `layer`: the three are in the report. `git ls-remote <url> <tag>` gives the whole commit of a library |
| Copied as they are | `scripts/penpot/pieces.mjs` | `changed`: nothing, the build takes it. `renamed`, `moved`: the new name or file. If it went to `common/`, take it out of the list and call it there |
| Done by hand here | the file of ours that it says | read the original in both versions and do here what it does now. Then the new names in `scripts/penpot/adapted.mjs` |
| Called by name from `src/` | where it is called | its parameters, what it gives back, and whether it does something else now |
| Commands of the server | the same | what is sent and what is read of the answer |
| Renderer | the same | the parameters, and the order and size of what it leaves in memory |
| Libraries | `shadow-cljs.edn`, `package.json`, `pins.mjs` | the version of Penpot, not a later one. Then `npm install` |
| Stand-ins | `stand-in/` | the name that is missing, with an error inside: nobody calls it here |

Rules:

- Never change a copied function, not even a little. If it cannot be used as it is, write one here and declare it in `adapted.mjs`.
- Before writing one here, look whether it can be taken whole with `pieces.mjs`. What only needs `app.common.*` nearly always can.
- Do not skip a finding because it compiles: what does something else compiles too. The ones of `Done by hand here` never fail by themselves.

## 3. Build and test

```sh
npm install
npm run build     # stops at the first copied function that is not there, and at any name that does not exist
npm test
npm run changes   # it has to end with 0
```

A picture that is not the same as before may be right, when Penpot paints it in another way: compare it with what its own page shows.

## 4. Prove it

Only against a Penpot **of your own** with the new version, never against one that people use. The proofs make a project, write in it and delete it.

```sh
penpot-cli login http://localhost:9001
npm run test:server
```

## 5. Say it

The version is also written in `README.md`, `NOTICE` and the first line of `shadow-cljs.edn`: `git grep` the old one. Then `CHANGELOG.md`, with what a person will see different.
