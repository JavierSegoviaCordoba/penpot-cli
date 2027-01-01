# The plan of the checks

What one "update" step of a job uses of `src/penpot_cli`, and where it is here. Progress is counted here.

States: **proven**, every recorded case gives the same answer as the program in ClojureScript; **ported**, written and with tests of its own, but the program
does it inside of the page and there is no answer to record; **caller**, one line of who puts the parts together; **later**, no update step uses it.

## The order of a step

`updating.cljs:14`. What changes the page is not here: the sync, the layout and the texts, and the tokens have crates of their own.

| | Step | Here | Of others |
|---|---|---|---|
| 1 | Each library is taken | | the engine |
| 2 | The swapped pieces go back to what their place says | `keep::out_of_place` | layout, for the sizes |
| 3 | The layers that do not follow their component follow it, only with `follow` | `verify`, then `keep::follow` | layout, for the sizes |
| 4 | The values of the tokens | | tokens |
| 5 | What a person put goes to the new layer, only with `keep` | `keep::carried` | the swap of a component, and the texts |
| 6 | The alignment of the texts | `keep::aligned` | texts |
| 7 | The pages are laid out, and the drawings go back into their frames | `keep::scale`, `keep::outermost` | layout |
| 8 | 3 and 7 again, three times at most, until nothing is left or the same is left | the same | layout |
| 9 | The pieces that moved in their frame go to their place | `keep::own_places`, `keep::outermost` | layout |
| 10 | The lines of the drawings that are new | `keep::lines` | |
| 11 | What nobody asked for | `guard::refusal` | |
| 12 | The changes give the same file | `same` | the engine applies them |
| 13 | The faults of the file, and the ones that a shared file already had | `verify` | |

What steps 3, 5 and 8 change is asked for: `tokens` in the layers that followed, `layers` in the ones that were carried.

## The functions

| Function | At | Here | State |
|---|---|---|---|
| `known?`, `allowed?` | guard.cljs:15, 17 | guard/allowed.rs | proven |
| `problems`, and what it uses | guard.cljs:20-44 | guard/mod.rs, guard/rules/ | proven |
| `letters`, `component-of` | seen.cljs:20, 22 | plain/letters.rs, design/component.rs | proven |
| `room`, `near-main` | seen.cljs:24, 36 | design/swapped.rs, design/mains.rs | proven |
| `with-place-tokens`, `out-of-place` | seen.cljs:47, 63 | keep/out_of_place.rs | proven |
| `own-marks`, `chosen`, `free-attributes`, `as-it-is?` | seen.cljs:107-121 | marks/own.rs | proven |
| `gap-source`, `given-axes` | seen.cljs:124, 134 | design/mains.rs | proven |
| `drawing-off` | seen.cljs:143 | keep/drawing/ | proven |
| `along`, `tied?`, `in-scale`, `off?`, `out-of-scale` | seen.cljs:155-193 | keep/scale.rs | proven |
| `ruled`, `same-family?` | seen.cljs:201, 208 | marks/rules.rs | proven |
| `tidy`, `blank` | verify.cljs:24, 30 | plain/tidy.rs | proven |
| `style-apart` | verify.cljs:39 | verify/against/letters.rs | proven |
| `looks-of-tokens` | verify.cljs:46 | verify/looks.rs | proven, without the letters |
| `values-of-tokens` | verify.cljs:55 | verify/numbers.rs | proven |
| `against` | verify.cljs:67 | verify/against/ | proven |
| `as-component` | verify.cljs:119 | verify/as_component.rs | proven |
| `own-content`, `with-gap` | verify.cljs:137, 145 | verify/own_content.rs, verify/gap.rs | proven |
| `faults` | verify.cljs:155 | verify/walk.rs, verify/drawings.rs, verify/scales.rs | proven |
| `no-theme` | verify.cljs:52 | | caller |
| `stale`, of fill, line and shadow | values.cljs:160 | verify/looks.rs | proven |
| `by-component`, `moved` | own_places.cljs:15, 26 | keep/own_places.rs | proven |
| `held`, `place-for` | carrying.cljs:13, 18 | keep/carried.rs | proven |
| `carry!`, which layer goes where | carrying.cljs:32 | keep/carried.rs | proven for one turn of each kind |
| `carry!`, what the new layer takes | carrying.cljs:48-53 | | needs the swap and the texts |
| `align-of`, `carry-align!` | carrying.cljs:57, 61 | keep/aligned.rs | proven |
| `as-asked`, the layers of `follow!` and `redraw!` | following.cljs:28, 33, 50 | keep/follow.rs | proven |
| `in-their-place!` | following.cljs:85 | keep/out_of_place.rs | proven |
| `thin`, `lines` | following.cljs:65, fixes.cljs:15-40 | keep/lines.rs | proven, `thin` ported |
| `put-in-place!`, which ones go first | laying_out.cljs:23 | keep/outermost.rs | ported |
| `hairs`, `lay-out-page!`, `lay-out-again!` | laying_out.cljs:61-79 | | needs the layout |
| `looked-at`, and its message | worker.cljs:73, 110 | guard/refusal.rs | ported over `problems` |
| The changes give the same file | worker.cljs:134-137 | same.rs | proven |

## Later

No update step uses them: `take_places`, `switching`, `related`, `copies`, `expected` (only with `--expect`), `token_names`, `combination`; of `seen`,
`place-corners`, `with-corners`, `content` and `differences`; of `values`, all but `stale`; of `fixes`, all but `lines`.

The letters against their typography need the fonts of the team. An update does not give them, so today's program does not look at them either.

## The same as today, on purpose

- The colour of a shadow is not compared with the one of its token, as `stale` leaves it out before it compares.
- `same` does not see a layer, or an attribute, that the changes give and the page does not have.
- A layer that did not change is not said to come out of its board when it is the board that got smaller.

## Not the same as today, on purpose

- A message that is cut never ends in half a letter.
- What makes today's check stop with an error of JavaScript, a path that is closed before it begins or the token of a shadow whose value is not a list, is
  refused with its reason. Also a regular expression that Rust does not have, as one that looks ahead.
