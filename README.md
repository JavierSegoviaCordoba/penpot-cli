# PenPot CLI

Reads and changes [Penpot](https://penpot.app) files from the command line, without opening the page. It works with Penpot's own code, and the
result was compared with the one of the page for the [operations](docs/operations.md) that it has.

It is not an official Penpot project.

## Install

It needs Penpot 2.20.0. With another version it reads and does not write. To build it: Node 24, Java 21 and git.

```sh
git clone https://github.com/JavierSegoviaCordoba/penpot-cli.git
cd penpot-cli
npm install
npm run build
npm link
penpot-cli login https://design.example.com
```

`login` asks for the email and the password once, and keeps only the session.

## Use

```sh
penpot-cli files                                                          # Team/Project/File
penpot-cli find "Shop/Screens" "Pay"                                      # which layer is it?
penpot-cli text "Shop/Screens" "Checkout > Pay button > Label" "Pay now"
penpot-cli switch "Shop/Screens" "Checkout > Pay button" State=Disabled   # another variant
penpot-cli picture "Shop/Screens" Checkout --out pictures
```

`penpot-cli --help` lists every command and `penpot-cli <command> --help` its options. Files and layers go by their name or their id. If a name can be
two things, a person is asked and a program gets the list and exit code 1. `--json` gives the whole answer.

- [Many changes in one file: `do`](docs/operations.md)
- [Many changes in several files as one: `run`](docs/jobs.md)

## What a write does

- `--dry` says what would change and writes nothing.
- It saves everything or nothing. It reads the files back and, if they are not what it worked out, it puts them back.
- It refuses what nobody asked for: a text, a token or a layer that would change without being in the command. `--allow` accepts one kind of change.
- It does not write in a file that somebody has open. To know it, it needs a `login` with a password, the recommended
  way: with an access token (`login --token`) Penpot does not tell it who has a file open, and it writes without looking.
- A big save goes in parts of whole boards, one after the other, so that the server is never given too much at once. Every part leaves a right file and, if
  one is not taken, all of them go back.
- A change in a library goes to every file that uses it, in the same write.
- A file that is behind its libraries takes no other change until `penpot-cli update`. `penpot-cli status --all` says which ones are.
- `penpot-cli history` lists the writes and `penpot-cli undo <job>` puts one back.

Exit codes: 0 done, 1 the command is not clear, 2 nothing written, 3 rolled back, 4 it could not be rolled back, 5 `check` or `status` found something.

## What has not been tried

It was made on Windows, against a Penpot of its own in Docker. Not tried: Penpot's own cloud (design.penpot.app), a server with other limits or with
file validation on, macOS and Linux.

## Copies that are different on purpose

`check` compares each copy with its component and `reset` puts it back. When a layer of a component takes its size or its colour from the place where
the copy is, say it in the name of that layer of the main component, or in the annotation of the component when it is the component itself:

| Mark | What a copy may have of its own |
|---|---|
| `@own: width` | that value; `height` and `color` too, with commas |
| `@own: all` | everything: a piece that wears what its place gives it, as an icon |

## Work on it

`npm test` needs no server. `npm run test:server` makes a project of its own in the server of `login`, tries every kind of write there and deletes it.

[MPL 2.0](LICENSE.txt). What comes from Penpot and from others is in [NOTICE](NOTICE).
