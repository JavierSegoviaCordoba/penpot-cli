# Faults

```sh
penpot-cli fixes "Shop/App" --out analysis        # writes nothing in Penpot: faults.json, and pictures of before and after
penpot-cli fix "Shop/App" --dry
penpot-cli fix "Shop/App"                         # the ones with one right answer, all or none
penpot-cli fix "Shop/App" --only card-color       # one marked ASK, that a person chose
penpot-cli fix "Shop/App" --only card-color:2     # its second proposal
penpot-cli fixes "Shop/App" --from blueprint      # only the rules of an extension
```

- `FIX` has one right answer. `ASK` has a likely one: show it to a person, with its pictures, and do not write all of them at once. `PERSON` has none.
- The ids come from the names of the layers, so they change with them. Take them from the last `fixes`.
- `fix` looks again before it writes. With `--design`, it refuses a file that changed on the server after it was downloaded.
- A copy that is different on purpose is said, and not mended each time: `@own` in its component, or the file of `PENPOT_CLI_RULES`. See
  [copies that are different on purpose](https://github.com/JavierSegoviaCordoba/penpot-cli/blob/main/README.md#copies-that-are-different-on-purpose).
