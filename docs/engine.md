# The engine in Rust and the page

`native/update` does what the page of Penpot does when it takes a library, and its result is compared with the page number by number, with no tolerance: the same file, as it was before, goes through
both. What is not equal is a fault of the engine, but for these, that are not equal between two runs of the page itself either:

- **The ids of the shadows** that a token gives are made at random in each run.
- **The last decimals of places and sizes.** The page puts the changes of a library together in groups by time, and lays out after each group. With another load of the computer the groups and their
  order are others, a layer is laid out some times more or less, and the last decimals of its place are others. How much depends on how far from the origin the layer is, as the renderer has numbers of
  32 bits: near 29,000 the next number is 0.002 away. Two runs of the page over the same big file, with boards out there and with the same input, were different in 14,175 numbers, the farthest
  0.003906; over a smaller one, in 107, the farthest 0.000077. Fed with the groups that one run of the page had, the engine gives that run, with no difference.

One thing is different on purpose: the guides of a board move with the board in every page of the file. In Penpot only the ones of the page that is open do. `"strict": true` in a job of
`penpot-update` does it as Penpot, and every comparison with the page asks for it.

A save puts back the numbers of before where a layer has only moved by rounding (`still` in `history.cljs`), with any engine, and `undo` puts back every number exactly as it was.
