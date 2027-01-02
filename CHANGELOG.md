# Changelog

Nothing here is a release yet: the repository has no tags.

## Unreleased

### Added

- A program in Rust takes the changes of the libraries, in seconds and many files at once. What it does not know yet fails, nothing of the job is written, and the end says where to report it and the
  same command with `--engine page`, the way of before. `PENPOT_CLI_ENGINE=page` is that for every command. `npm run build` makes it if there is a Rust. See the README.
- `update` and `undo` save with a program in Rust too (`native/save`) and take less than 1 GB in all, where they took up to 6. The guard, the version of before, the look back and all or nothing are the same.
- `update --double-check`: the engine of Penpot also looks at how each file is laid out before it is saved, as it always did before. It takes some GB.
- `plugin-data` with `value: null` takes the name of the plugin off the layer too, when it was its last data: in JSON it hid the data of a plugin whose name is written the same there.
- `was` in the operation `plugin-data`: the value that was read. If somebody changed it meanwhile, nothing is written.
- `fixes --json`: each fault has its `kind`, as `{ "type": "without-token", "property": "color" }`, so a program does not look for words in its text. See `docs/json.md`.
- `version`: the one of the program and the one of the Penpot that it writes in. With `--json`, a program sees the format of the answers before asking for a write.
- `extension`: a plugin of Penpot brings here its commands, its rules, that come out in `fixes` and `fix`, and what is right in its data, that is looked at before it is written. It is added with the
  same address as in Penpot. See `docs/extensions.md`.
- `picture --language <code>`: the boards with the words of another language, that an extension gives with its `translations`, laid out again and without saving anything, and
  the texts that have no words there or do not fit.
- `fixes` and `fix` have `--from <extension>`, and a fault can have several proposals: `fix --only <id>:2`.
- `replace`, an operation: a copy of a component takes the place of a board drawn by hand and keeps its words, links, icons and the changes of each copy inside. What the
  component has no place for is refused, and nothing is written.
- `--design <folder>` in `files`, `find`, `tree`, `layer`, `components`, `tokens`, `check`, `picture` and `fixes`: files that were downloaded before, with no account and
  no server. See `docs/design-folder.md`.
- `diff <file...> --from <version>`: the boards that look different since a saved version, by their pixels, with a picture of before and after of each one and the layers that may be the
  reason. Exit code 5 if any. See the README.
- `diff --expect <rules>`, a second mode of `diff`, that without it does what it did: says what is expected to look different (`layer:` by id or name, with all
  inside; `library`, the components that changed in the libraries; `component:`, `board:` and `images`; `+box` if those may also move or change size), so that
  only the rest fails, with its layers and pictures. A name that several layers have is refused. See the README.
- `diff --board <names or ids>`: compares only those boards, and says how many it left out.
- `fixes`: the faults of a design, each with an id, the reason and, when there is a right answer, its fix and a picture of before and after. `faults.json` with `--out`.
- `line-width`, an operation. The fix of the lines of a drawing uses it and keeps the token of their colour.
- `fixes` also says each gap, padding, margin or corner written by hand in a design that has tokens for them. The one token with that value is an `"ask"` fix.
- `fix`: writes the sure fixes, all of them or none. `--only <id,id>`, `--dry`, and with `--design` it refuses a file that changed since it was downloaded. A fix that
  only an equal value proposes (a colour by hand that is the colour of one token) is `"ask": true` in `fixes`, and `fix` writes it only when it is named with `--only`; without
  it, it says how many it left.
- `run`, `resume` and `update --all` have `--independent`, and a job `"independent": true`: when a piece fails, the ones that do not need it are saved, as one thing, instead of
  nothing. Without it, all or nothing as always. Exit code 6: only a part was done.
- Downloaded files stay on the disk of the user, and one is downloaded again only when it is another one on the server. `PENPOT_CLI_CACHE_MB` is how much they may take,
  and `0` keeps none. See the README.
- `tag <name> <file...>`: a version with that name in several files, in all or in none.
- `undo` without a job puts back the last write. `fonts <folder>` brings the fonts of a folder with a design.
- `script`, `picture --around --back --only-board --whole-pixels --layers --boards`, `update --from`, `reset --keep`, the `tokens-from` operation and the `@own` marks.
- `PENPOT_CLI_RULES`: what a design chooses screen by screen, from outside the design.

- `fixes` finds, and `fix` mends, three more faults: a piece of a copy that follows a layer that its component does not have anymore (it said nothing of it, and no update reached
  that piece), a drawing painted out of its box, and a copy that lost the token of its component and kept its value. A piece that is not made as its component is only said.
- The operation `follow-again`: a piece of a copy follows its component again, and keeps all that it has.
- `npm run changes`: looks for a newer Penpot and says what it changes in what this program takes from it: the functions copied as they are, the ones done by hand here, the
  ones called by name, the commands of the server, the renderer, the libraries and the stand-ins. See `skills/penpot-update`. `--from <version>` looks back, from a version to the
  one in use.
- `npm run pins [-- <version>]`: writes what is only a number of a version of Penpot: its commit, the layer of its renderer, the versions of the libraries and the texts that say it.
- `npm run test:temporary`: the tests that write, against a Penpot that lives in Docker only while they run.
- A new Penpot opens a pull request by itself (Renovate), and a workflow writes there what is pinned, builds, tests, and says in a comment what fails and what has to be read.

### Fixed

- A write that failed and went back right could say that it could not go back, when it had moved a page or changed a colour of the library: what has no number of its own was counted as not put back.
- A program that was stopped while the server received its save could say that all was as before, and the save arrived after it. Every write closes the way to it first, and only when the server did
  not answer. What somebody else saves at that very moment is put back, and it is said that the file has it: Penpot by itself would have left it only in a version.
- Two commands that started in the same second could share one record of the history, and one of them could not be undone. Each one has its own.
- A write that went back once its libraries were marked as taken left the marks, and the next `update` did not offer those changes. It does.
- A library that somebody changed during an `update` was marked with the time of the end, and what they did was not offered again. Now it is not marked, and it is said.
- `update` does not touch a file that a write left half changed and could not put back: it says the `undo` that does it, and so does the failure itself.
- Without memory for the programs in Rust it is said, and not that Rust has to learn something.
- A save with a server that said nothing more broke the program and could leave a file changed. Now it waits, goes back or says which files may have changed. A fault of the program itself in the
  middle of a save ends in the same way, a request that got lost has a limit, and `undo` of a write that was cut puts it back.
- Each renderer asked the system for 270 MB that it did not use. It starts with 16 and grows.
- An update that works out again a boolean, or other drawing, was sometimes refused with "the page has something that its changes do not give": its lines were compared with bytes that mean nothing.
- `fonts` reads only the texts of each file, so it takes seconds and not minutes in a folder with many big files.
- `swap` of a copy that is directly in the page and has swapped pieces wrote on another layer, or said that Penpot had not put the new component: Penpot leaves the new copy behind other
  layers, and it was looked for where the old one was. When the main of the new component was there, it was the main that moved and took the size of the copy. Now it is found by its id.
- `undo`, and what puts back a save that fails, leave every number exactly as it was: what had moved less than 0.001 of a pixel stayed where the write left it.
- In a computer with a lot of work the program had 15 seconds to start, and after them it was said that it had ended. Now it is waited for while it is alive, up to two minutes.
- `--dry` with nothing to write says `NOTHING TO CHANGE`, and a file that has nothing to take from its libraries says it. In `--json`, `error` has the reasons of the first pieces that failed too.
- After an `undo` or a `restore`, `update` takes the libraries again. Penpot keeps the date at which a file took them and it does not go back, so it was said that there was nothing to change.
- `duplicate-page` left the layers of both pages with the same ids, as Penpot does, so a change by id was of two layers. Each layer of the new page has its own, and the
  links, the cells, the guides, the flows and the data of the plugins that named a layer of the page name the new one. A page that was duplicated before keeps its ids.
- `switch` and `swap` keep what the copy says of a layer that the new component has too, also when its value is the same there: the tokens, the data of the plugins, the name
  and the size of a piece inside. Penpot only takes what is different to the new one. Several values in one `switch` go straight to their variant, and the words are not lost in
  another one in the middle; and the pieces stay in the order of the component, also in a grid. A swapped piece took the name
  of its new component; it has the one of its place, when that is another one.
- `set` with only a `width` also fixed a `height` that hugs what is inside, and took its token off, without saying it: what grew later came out of the board. It writes only the
  sides that it is asked for.
- A drawing inside of a nested copy came out of its box when something above that copy changed its height in the library: it was moved twice. It goes with its box now, in the
  files that use the library and in the library itself. Before, the write was refused with `comes out of`.
- A change in a library is twice as fast in the files that use it: they were updated once to see whether they were behind and once more to do it, and each page that was right was
  opened two times. What the program says meanwhile no longer calls a long step of Penpot stuck: it says how long it is without a word, and when it would be ended.
- A write in a file whose texts have the token of a typography was refused with `no font` in some cases, although Penpot has that font.
- `fixes --from` tries only the fixes of that extension, and not the ones of all the rules to say nothing of them.
- `fixes` tries each proposal over the file as it is, and not over what another proposal of the same fault did: the second one could be said to be impossible, or look right, because of the first.
- An error of the renderer of Penpot, and a program that goes away, are known by what they are and not by their words.
- What is written in a copy that had nothing of its own (its words, its name, that it is hidden, another component in its place) is a change as any other. Only what was already written by hand was looked at.
- A `script` that waited for something that never comes, as a command of the server that does not exist in a page without a browser, never ended. It ends now, and says for what it waited.
- `check` compares the shadows whole and not how many there are, says the letters and the colour of a text apart, and looks at the colours, the lines, the shadows and the letters of
  the tokens, not only at their numbers.
- `fixes` and `status` say when no theme is on, so that the values of the tokens could not be looked at. `status` ended in `UP TO DATE`; it is `NOT ALL LOOKED AT` now, with exit code 5.
- `fix` compared how many faults there were before and after, so a new one passed when another one went away. It compares which ones.
- `restore` looks at the whole file, also its tokens, colours and components, and it is in the history: `undo` puts it back.
- `resume --fix` looks at the data of a plugin with its extension, as `run` does.
- `set` with a value and a token of another thing with a similar name (`width` beside `stroke-width`) did not say it when Penpot does not take the value.
- When the answer of a save is lost, the file is looked at for a minute before saying that it was not saved, and Node no longer ends by itself a request of more than 300 seconds. A minute
  is a minute: it was 60 tries, that could be half an hour. What the server does answer, as a session that has ended, is said at once.
- Somebody who has the file open and takes long to say it is no longer forgotten.
- A font that could not be brought is an error: the texts were measured with another one and saved so. One that Penpot does not have is as in its page.
- A long sum is no longer taken for a process that is stuck: it has five minutes, and not 41 seconds.
- The rules of `PENPOT_CLI_RULES` are the ones of each command. The program that stays in memory went on with the ones of the first.
- `create`, `rename`, `publish`, `unpublish`, `link`, `unlink` and `save` do not write either in a Penpot of another version.
- An opacity that goes from 0.080 to 0.075 is a change, and not `NOTHING TO CHANGE`.
- The answer of a small change no longer gives the id of a version that has just been deleted.
- `stop`, `login` and the question of the version of Penpot have a limit.
- When somebody else saved the same file at the same time, a write could end in `SAVED` with its tokens, colours or pages not there, or without having been able to read the file
  back. All that it changed is looked for now, and what cannot be read is never taken for saved.
- A write that could not be put back change by change went back with the version of the whole file, also when somebody else had saved after it, and their work was lost with an "as it was before". The
  version is only used when every save since then is of the write itself; if not, it is `ROLLBACK FAILED` and nothing of the others is touched.
- An error after something was sent said `NOTHING WRITTEN`, and in a job it took the place of what `undo` needs. It is `NOT KNOWN` now, with exit code 4 and what to do, and an old
  file of the history that cannot be taken away no longer spoils a write that is saved.
- `diff` no longer says that every layer of a board moved when only the board has another place on its page.
- A piece swapped in a board without layout came with the size of its new component: it keeps the size, the place and the edges of the one before.
- An update gave the texts of the copies the alignment of their component, also where a person had chosen another one, which Penpot does not write down.
- `set` with a token of a size, padding, gap or margin moved the layers around that have a margin of one side only, as a badge with 8 under it: they are laid out again as the
  page of Penpot does.
- `swap` keeps the corners that the place gives to a piece, as the rounded ones of a picture in a card, with their token. The new picture came out square. `check` takes them as
  right, and not as something of its own.
- The lines of a drawing go with its size when `swap` or `update` makes it again in a smaller or bigger place: the thin ones of a small picture were a blot. `fixes` finds the others.
- the program that stays between commands kept its memory for an hour, also the one of an older build, that nobody calls: it ends after 15 minutes without work, and after one
  when the computer is short of memory or there is another build. `PENPOT_CLI_IDLE` as before.
- A command whose program ends in the middle says why: that there was no memory left, how much it was using and what to do, or the error that ended it. It only said "the program
  ended before it wrote anything". The same for the process of one file, that said only its exit code.
- `fixes` on a folder with many big files does not need the memory of all of them at once: each file is looked at in a process of its own, as many at the same time as fit
  in the free memory and the cores of the computer, and the others wait. The pages that a job opens wait in the same queue. One that dies says why and the others go on; if
  it had no memory, it is run again by itself with fewer beside it and at last alone, and how much each file took is remembered for the next time. `fixes` says which files it could not look at, and ends with exit code 6.
- A piece of a job that needs one that failed is not tried, and the answer says which ones were not tried because of which.
- A piece that is swapped, and one that an update makes again, keeps the tokens of its margin and of its least and most size, that belong to its place. It kept the value and lost the token.
- An operation that lays a board out again, as its height, does not take the tokens of the sizes off the layers inside whose size only changes in its last decimals. It said nothing of it.
- `do` keeps the tokens that it was asked for until its last operation. Penpot took the token of a size off when a later operation laid its board out again or combined it in
  variants, and nothing said it. They are put back, and it is an error if one does not stay. What an operation takes off on purpose stays off.
- `undo` puts back what a plugin keeps in the file, key by key. Before, it only could with the data of a layer.
- `update` left some swapped pieces as their component is and not as their place says: a hidden icon was seen again, and another one lost its width. They have again what
  the layer of their place says, and a write that shows a hidden swapped piece without being asked is refused.
- `to-variants` keeps the whole name of a component with a path.
- `add-variant` with `props` left the new variant with a value that Penpot makes up, as `Value 6`, in the properties that were not said. It has now the ones of the
  variant that it copies, and it is refused if another one has them.

### Changed

- **`--json` has one format, with a number**: `{ "format": 1, "command", "outcome" }`, the same for every command, also when it fails. Each `outcome` has a `type` and only
  its fields, nothing is null and no list is cut. The answers of before are not there any more, and `faults.json` has the new one too. See `docs/json.md`.
- `--theme` is one theme, and several are one picture with all of them: `--theme "Mode/Dark" --theme "Brand/Blue"`. Before, a comma made a picture of each one, so two
  groups could not be asked for at the same time, and a theme with a comma in its name could not be asked for at all. `--themes themes.json` asks for several pictures.
- `picture` ends with exit code 6 when a picture is not whole: a token without a value there, or a kind of drawing that is not painted. Before, it said it and ended with 0.
- `picture --layers` goes with `--json`: the boxes are in the answer, and not in a JSON beside each picture.
- **A `script` is asked for what it loses.** What it changes in the words, the tokens, the links, the components or what is hidden needs `--allow`, as anything that nobody asked for. Before, a script could
  lose them without a word. What it adds, moves and names needs nothing.
- A layer that comes out of its box is said also when the name of the box has `@scroll`: that name is of no use here.
- `swap` makes sure that the piece keeps its links, the name that a person gave it and that it fills its place, and fails when Penpot takes the piece away.
- `remove` refuses a hidden layer of a copy: Penpot only hides the layers of a copy, so it said that it was done and nothing had changed.

- It runs the page of Penpot, without a screen, in page processes of its own, instead of calling its functions one by one. A job takes the files that use
  a library in by itself, and says its pieces `File: update`.
- A big save goes in parts of whole boards from 24 MB (`PENPOT_CLI_MB`), and a board that is bigger is cut by what it has inside.
- `link` refuses an action without a type that Penpot knows, or without its destination: it was saved as a link to nowhere.
- A value that Penpot does not take is an error, not a silent no: a layer asked to go inside itself is refused.
- A job that is saved and has faults ends with `SAVED BUT NOT RIGHT`.
- `"ops": []`, `"edits": []` and `"resets": []` are refused.
- An `allow` of a job that does not exist, as `"outside:content"`, is refused before anything is worked out.
- A file is not "behind its library" when what its library offers changes nothing once the layout is made again (a button that hugs its text).
- A line with a `strokeWidth` loses the widths of its sides.
- `picture` paints each picture in a renderer that starts new, with only that layer, its fonts and its images, and puts the layers in it in the order of Penpot's page, so a picture is the same bytes
  whatever was painted before it, in any order and in any process. Before, the same design painted twice could differ in some vectors (a thin line with another edge, up to 230 of 255 in a channel); it takes about a third more time. The boards of `--boards` are
  painted all at the same place, not 4000 units apart: their pixels no longer depend on their place in the list.
- The content of a copy in `reset` (`content`) is gone: `update` with `keep` and `reset` with `keep` keep what a person wrote.
- With an access token alone, a job of two or more files is saved. Before, it was always rolled back, because after a save the program asked who has the file open, and Penpot does not say it to a token.
- A library is changed even when the update of a file that uses it would be refused: that file counts as behind, and its own update gives the reasons. Before, the whole job stopped with "it could not be tried whether...".
- Nothing hangs in silence. A command that takes more than ten seconds says every ten what it is doing, or which command it waits for, in the error output. When the one who asked goes away (Ctrl+C, a
  limit of time), its work ends, unless it is already writing; before, it went on and the next commands waited for it without a word. While a page process works it says so every five seconds, and it is waited for however long it takes; from when it stops saying it, it has five minutes before it is ended; one operation whose events do not end in two minutes is an error.
- A picture that comes from a library (a component with a photo) is saved. The server copies it into the file with another id, and that was taken for a write that went wrong and, when it was put back, for the change of somebody else: it ended in `ROLLBACK FAILED`.
- While Penpot owes an answer it is asked every five seconds whether it is there (`/readyz`). As long as it is, it is waited for without a limit, and the command says in what it works. From the first sign that it may be down it has 30 seconds, and then it is an error.
