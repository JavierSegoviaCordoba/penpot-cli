---
name: penpot-cli
description: How to read and change Penpot files from the command line with penpot-cli, and how to install or write its extensions. Read it before running a penpot-cli command that writes, before writing a list of operations or a job, before mending the faults of a design with it, and before making an extension for a Penpot plugin.
---

# Using penpot-cli

It opens a Penpot file with Penpot's own code, without a browser. `penpot-cli --help` lists every command and `penpot-cli <command> --help` its options: look
there before you guess one.

| You are going to | Read |
|---|---|
| Change something | [Writing without surprises](topics/writing.md) |
| Look for faults and mend them | [Faults](topics/faults.md) |
| Install, update or make an extension | [Extensions](topics/extensions.md) |

## Names

- A file is `"Project/File"`, its id or its address in the browser. A layer is `"Board > Row > Label"`, the end of that way, or its id.
- A name that can be several things ends with exit code 1 and the list of them. Take the id from there: do not try other names.
- `penpot-cli find "Shop/App" "Pay"` says which layers have those words in their name or their text.
- Boards of two widths can have the same name: `tree` gives each one with its size and its id.

## Reading

```sh
penpot-cli tree "Shop/App" Checkout                    # the layers, one inside the other
penpot-cli layer "Shop/App" "Checkout > Pay"           # all that Penpot keeps of one, with the data of plugins
penpot-cli picture "Shop/App" Checkout --theme "Mode/Light,Mode/Dark" --out pictures
penpot-cli check "Shop/App"                            # is every copy like its component?
```

- `--json` gives the whole answer, for programs.
- A command waits for its turn behind a long write of another one, and says for which. Let it wait, or run it in the background: do not stop the other one.
- `--design <folder>` reads files that were downloaded before, without a server nor an account. See [a design in a folder](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/design-folder.md).
- `penpot-cli diff <file...> --from <version> --out <folder> --json` says which boards look different since a version, with a picture of before and after of each
  one. Save a version before a big change (`penpot-cli tag <name> <file...>`) and run it at the end: every board in the list has to be one that you wanted to change.
- `picture ... --language es` paints a board with its translations, laid out again, and saves nothing. It lists the texts without one and the ones that do not fit. It
  needs the extension of the plugin that keeps the translations.
- Look at the picture before you say that something is right. `check` does not know if a design looks good.

## Exit codes

| | |
|---|---|
| 0 | Done |
| 1 | The command is not clear |
| 2 | Nothing was written |
| 3 | It was written and put back |
| 4 | It could not be put back: stop, and tell a person |
| 5 | `check`, `status`, `fixes` or `diff` found something. It is an answer, not an error |
| 6 | Only a part was done: the answer says what was left out and why. Do not go on as if it were all |

## The account

- `penpot-cli login <server>` is for a person: do not ask for a password, and do not print a session or a token.
- Look at which server a command goes to. It is the last one of `login`, unless `--server` or `PENPOT_CLI_SERVER` says another one.
- An access token does not tell who has a file open, so with it somebody can be working there.
