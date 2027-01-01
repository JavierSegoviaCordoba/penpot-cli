# Operations: `penpot-cli do <file> <operations.json>`

The file is a list of operations. They run one after the other, each sees what the ones before did, and all of them are one write.

```json
[
  { "op": "board", "page": "Page 1", "as": "$card", "name": "Card", "width": 320, "height": 200, "fills": ["#ffffff"] },
  { "op": "layout", "id": "$card", "type": "flex", "layout": { "layout-flex-dir": "column" } },
  { "op": "set", "id": "$card", "tokens": { "space.md": ["p1", "p2", "p3", "p4"] } },
  { "op": "text", "to": "$card", "text": "Hello Jane Doe", "fontSize": "16" },
  { "op": "component", "id": "$card", "as": "$main" }
]
```

- `id` is the id of a layer (`penpot-cli find` says it) or `"$name"`, the `as` of an operation before.
- `to` is the layer where a new one goes, or `"page"`. A new layer on the page itself says `"page": "Page 1"`.
- `index` is the place among its siblings, as they are seen.
- A value written by hand takes off the token of that attribute, as in the page.
- A change in a main component goes to its copies before the next operation, and to the copies of other files in the same write.
- An unknown operation, field or value is refused and nothing is written. So is a value that Penpot does not take: after each `set` the layer is read again,
  and a layer that did not go where it was asked, or a weight, a width or a colour that Penpot left as it was, is an error.
- When `strokes` gives `strokeWidth`, the widths of each side (`strokeWidthTop`...) go: they would win over it.

## Layers

| op | fields |
|---|---|
| `board`, `rectangle`, `ellipse`, `text` | `to` or `page`, `index`, `as`, and whatever `set` takes |
| `path` | `d`, with `to` or `page`, or `id` to change one |
| `svg` | `svg`: the drawing or the name of a file; `to` or `page`, `index`, `x`, `y`, `name` |
| `set` | `id`, and any of the values below |
| `style` | `id`, `of`: the words (or `from` and `to`), and values of text: only that part changes |
| `move` | `id`, `to`, `index`; in a grid `row` and `column` |
| `order` | `id`, and `at`: front, back, forward, backward; or `index`; or `children`: the ids of all the children |
| `remove` | `id` or `ids`; a layer of a copy is only hidden, and one that is already hidden is refused |
| `line-width` | `id`, `width`: the thickness of the first line of the layer. Penpot takes off the token of its colour, that a `set` after it gives again |
| `follow-again` | `id` of a piece of a copy whose component made that piece again: it follows the new one, and keeps all that it has |
| `duplicate` | `id`, `as` |
| `group`, `mask`, `boolean` | `ids`, `name`, `as`; `mask` takes also the `id` of a group; `boolean` has `type`: union, difference, intersection, exclude |
| `unmask` | `id` |
| `layout` | `id`, `type`: flex or grid, `layout` |
| `track` | `id` of a grid, `kind`: row or column, `do`: add, change, remove, move; `index`, `type`: fixed, flex, auto, percent; `value`, `to` |
| `cell` | `id` of a layer in a grid, and `row`, `column`, `rowSpan`, `columnSpan`, `areaName`, `alignSelf`, `justifySelf`, `position` |
| `link`, `unlink` | `id`, `event`, `delay`, `action`, as `{"type": "navigate-to", "destination": "<id of a board>"}`; the types are `navigate-to`, `open-overlay`, `toggle-overlay`, `close-overlay`, `previous-screen` and `open-url` (with `url`); `unlink`: `index` |

Values of `set`:

- any layer: `name`, `hidden`, `blocked`, `opacity`, `blendMode`, `x`, `y`, `parentX`, `parentY`, `width`, `height`, `rotation`, `flipX`, `flipY`,
  `proportionLock`, `constraints` `{h, v}`, `fixedWhenScrolling`, `corners` (one or four), `clip`. With only `width` or only `height`, the other side stays as it is, also if it hugs
- paint: `fills` and `strokes` as Penpot keeps them; a fill can be also `"#rrggbb"`, `{"image": "file.png"}` or `{"libraryColor": "Name"}`; `shadows`, `blur`,
  `backgroundBlur`
- text: `text`, `runs` `[{"text": "Total", "fontWeight": "700"}]`, `growType`, `fontFamily`, `fontWeight`, `fontStyle`, `fontSize`, `lineHeight`,
  `letterSpacing`, `textTransform`, `textDecoration`, `align`, `verticalAlign`, `direction`
- tokens: `tokens` `{"color.primary": ["fill"]}`, `drop-tokens` `["fill"]`. The ones asked for are there after the last operation, or it is an error
- `layout`: the attributes that Penpot calls `layout-...`: `{"layout-gap": {"row-gap": 8}, "layout-item-h-sizing": "fill"}`

## Components

| op | fields |
|---|---|
| `component` | `id` or `ids`, `as`: `"$x"` is the component and `"$x.main"` its layer |
| `edit-component` | `component`, `name`, `annotation` |
| `copy` | `component`: name or id, `props` `{"State": "Hover"}`, `library`, `to` or `page`, `index`, `as`, and whatever `set` takes |
| `replace` | `id` of a board drawn by hand, `component`, `props`, `library`, `as`, `into`: a copy of the component takes its place, with everything that the board has: its name, links and place, the words of its texts (by the name of the text) and each copy inside, with its own changes, in the next place of that component. A place that is left over is hidden. What has no place is refused. `into` `{"<id of a copy inside>": "<name of the place>"}` chooses the place |
| `detach` | `id` |
| `update-main` | `id` of a copy: its changes go to its component |
| `to-variants` | `component`, `as`: `"$x"` the group, `"$x.second"` and `"$x.second.main"` the variant that Penpot adds |
| `combine` | `components`, `as` |
| `add-variant` | `component` or `id`, `props`, `as` |
| `property` | `id` of the group or `component`, and `add`, `remove`, `rename` `[name, new name]` or `value` `{"Size": "Small"}` |

## Pages and library

| op | fields |
|---|---|
| `new-page` | `name`, `background`, `index`, `as` |
| `set-page` | `page`: name or id, and `name`, `background`, `index` |
| `duplicate-page` | `page`, `name`, `index`, `as`. The layers of the new page have ids of their own |
| `remove-page` | `page` |
| `color` | `name`, `color`, `opacity`, `gradient`, `as`; with `id` it changes one |
| `typography` | `name`, `fontFamily`, `fontWeight`, `fontStyle`, `fontSize`, `lineHeight`, `letterSpacing`, `textTransform`, `as`; with `id` it changes one |
| `remove-color`, `remove-typography` | `id` |
| `apply-typography` | `id` of a text, `typography`, `library` |
| `token` | `set`, `name`, `type`, `value`, `description`, `rename`, `remove` |
| `rename-tokens` | `renames` `{"old.name": "new.name"}`: many tokens get another name in all the sets, and every use says it |
| `repoint-tokens` | `renames` `{"old.name": "new.name"}`: in a file that takes its tokens from a library, its layers say the new names. `token` with `rename` does it by itself in the file of the token |
| `token-set` | `name`, `rename`, `remove`, `on` |
| `theme` | `name`: `"Mode/Dark"`, `sets`, `on`, `rename`, `remove` |
| `tokens-from` | `library`: the linked library that gives its tokens to this file; nothing, for its own ones |
| `plugin-data` | `id`, `page`, `component` or nothing for the file; `namespace` or `plugin`; `key`, `value`. With `was`, the value that you read, or `null` if there was none: with another one now, nothing is written |

## `script`

`penpot-cli script <file> <code.js>` runs JavaScript inside the page, with the `penpot` and the `storage` of the plugins of Penpot, and these helpers: `layer(id)`
for a layer by its id, `wait(ms)` and `open(page)`. It is one write; use it for what the operations do not say. Nobody can know what a script does on purpose,
so it may add, move, order and name layers, and all the rest that it changes or loses (words, tokens, links, components, what is hidden, sizes) is refused until `--allow` names it. It ends
with an error when it waits for something that never comes.

```js
const label = await layer('3f1c...');
label.characters = 'Hello Jane Doe'; // --allow texts
```

## What it refuses

Changing the structure of a copy, a component inside itself, a place by hand inside a flex or a grid (use `index`, or make the layer absolute), turning a
layer inside a copy, and a font that Penpot does not have.

It does not have comments, ruler guides, export settings, uploading fonts, importing `.penpot` files, or PDF and SVG as output.
