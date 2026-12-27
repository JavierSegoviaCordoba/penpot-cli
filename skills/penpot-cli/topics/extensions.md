# Extensions

What a Penpot plugin adds to penpot-cli: its commands, its rules and what is right in its data. The whole format, with an example, is in
[docs/extensions.md](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/docs/extensions.md).

## Installing one

```sh
penpot-cli extension add https://plugin.example.com/manifest.json   # the address of the plugin, or a folder of this computer
penpot-cli extension                                                # the ones that there are
penpot-cli <extension>                                              # its commands
penpot-cli extension update
```

- **It is a program that runs with your permissions.** Add only one that a person trusts and asked for.
- It is a copy: after building the plugin again, run `extension update`.
- When it has no command that its docs name, or refuses data that is right, it is an old copy: update it.

## Making one

1. One file, `penpot-cli.js`, beside the `manifest.json` of the plugin, that imports only what Node has. Its default export needs `api: 1`, `name`, `version` and
   `summary`.
2. `read` gives what the rules and the commands need, and gives nothing for a file without the data of the plugin.
3. `data.check` says why a value is not right. `do`, `run` and `resume` ask it, so nobody writes what the plugin cannot read. `script` does not ask it.
4. `data.marks` changes a key in each write, so an open window of the plugin knows that it has to read again.
5. A fault has `autoFix` only when there is **one right answer and nothing is lost**. With several answers, `proposals`. If in doubt, a person decides.
6. A command writes with `c.write(file, ops)`: it is all or nothing, `--dry` works and `undo` puts it back. Never write from `read` nor from `c.page`.
7. Take the rules from the same code as the window of the plugin, so both say the same.

Try it from its folder: `penpot-cli extension add ./dist`, its commands with `--dry`, and `penpot-cli fixes "Shop/App" --from <name>`.
