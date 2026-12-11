# `ui.skin`

The `ui.skin` namespace changes how the modern UI looks: its sprites (bars, icons, job icons, buttons, list rows,
markers ...), its palette colours and its window frames. Every built-in panel draws with them, so a skin changes the
whole interface at once, and your mod's windows (which use the same kit) change with it. Changes last while your
mod is loaded; when it unloads, the interface looks as it did. If two mods change the same thing, the last call wins,
and a mod giving a thing back only takes away its change.

Every function that changes something needs the `ui.native` permission. To move, scale, fade or hide the built-in
panels instead, see [ui.native](ui.native.md#modern-panels).

The classic UI draws the game's art from its DAT files: change it with a DAT pack (a folder of replaced files,
see Settings > DAT Packs), not with `ui.skin`.

```lua
-- Red HP bars, a warmer gold, and a darker window.
ui.skin.sprite("gauges/hp_full", "art/hp_full.png")
ui.skin.colour("gold", {255, 190, 90})
ui.skin.frame("window_normal", {top = {20, 16, 14, 235}, bottom = {8, 6, 6, 235}})
```

## Functions

| Function | What it does |
| --- | --- |
| [`ui.skin.sprite(name, sprite)`](#uiskinsprite) | Replaces a sprite with a PNG from your mod's folder, or with one of the game's own. |
| [`ui.skin.colour(name, colour)`](#uiskincolour) | Sets a palette colour. |
| [`ui.skin.frame(name, frame)`](#uiskinframe) | Changes a window frame's border and its inside's colours. |
| [`ui.skin.metric(name, value)`](#uiskinmetric) | Sets a size: the text's, or the room inside a window. |
| [`ui.skin.font(slot, path)`](#uiskinfont) | Fills a font slot with a font file from your mod's folder. |
| [`ui.skin.style(what, name)`](#uiskinstyle) | Picks how window borders, list rows or tabs are drawn. |
| [`ui.skin.panel(panel, properties)`](#uiskinpanel) | Sets how one HUD panel is drawn: its width, its rows, which parts it shows, its form. |
| [`ui.skin.place(panel, place)`](#uiskinplace) | Says where a panel stands until the player moves it. |
| [`ui.skin.list()`](#uiskinlist) | The names of every sprite, colour, frame, metric, font slot and style you can change. |
| [`ui.skin.reset()`](#uiskinreset) | Gives back everything your mod changed. |

## `ui.skin.sprite`

```lua
ui.skin.sprite(name, path)
ui.skin.sprite(name, {path = ..., slice = ...})
ui.skin.sprite(name, {game = ..., index = ..., slice = ...})
```

Replaces one of the modern UI's sprites with a PNG from your mod's folder. The sprite keeps its size on screen and its
nine-slice insets (the borders of a sprite that stretches, such as a bar or a row), so the PNG only has to be drawn at
the sprite's proportions: `ui.skin.list().sprites[name]` gives its size in logical pixels, and the pack's art is
twice that. A bar is drawn as two sprites, `gauges/<kind>_empty` and `gauges/<kind>_full` (the full one cut at the
bar's value).

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The sprite's name, such as `"gauges/hp_full"`, `"jobs/war"` or `"controls/list_row_selected"`. |
| `path` | `string`, `table` or `false` | yes | A PNG in your mod's folder, or a table (below); `false` gives the sprite back. |

**The table's fields**

| Field | Type | Description |
| --- | --- | --- |
| `path` | `string` | A PNG in your mod's folder. |
| `game` | `string` | In place of `path`: a sprite library of the game's own menus, by its name as the game's files have it (`"menu    windowps"`, eight characters then the library's). |
| `index` | `integer` | With `game`: the sprite's number in the library, from 0. Default 0. |
| `tint` | `{red, green, blue}` | With `game`: what to multiply the sprite's colour by, each 0 to 4 and 1 for unchanged. The game draws one piece of art in several colours this way: its HP, MP and TP bars are one sprite. |
| `slice` | `{left, top, right, bottom}` | The image's own nine-slice insets, in the sprite's logical pixels, in place of the pack's: for art that is not cut as the pack's. |

**The game's own art.** A `game` sprite is read from the player's game files when your mod sets it, so a skin can
dress the modern interface in the game's art without shipping any of it. It is drawn unfiltered, as the game draws
its pixel art. `vana-client ui-dump --id 39542 --out <folder>` writes the in-game menus' libraries as pictures with a
listing of every sprite, which is where the names and numbers come from. The art is there once a character is in
the game: set `game` sprites from your `login` handler, not at load.

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no sprite "..." (ui.skin.list() names them)`.
- A file outside your mod's folder, missing, or not a PNG: the file's error.
- A `game` sprite that is not there: `no game sprite 3 in "menu    windowps"`; before the game's art is loaded,
  `the game's UI data is not available here (only in the mod phase)`.

**Example**

```lua
-- Your job icons.
for _, job in ipairs({"war", "mnk", "whm", "blm", "rdm", "thf"}) do
  ui.skin.sprite("jobs/" .. job, "jobs/" .. job .. ".png")
end
```

## `ui.skin.colour`

```lua
ui.skin.colour(name, colour)
```

Sets one of the modern UI's palette colours. Text, titles, bars' numbers, cursors and the kit's widgets take their
colours from the palette, and so do the tints, highlights and shadows the panels draw themselves;
`ui.skin.list().colours` names them all.

The palette's names, by what draws with them:

| Names | What they colour |
| --- | --- |
| `text`, `muted`, `gold`, `focus`, `bronze`, `surface`, `charcoal` | Text, quiet text, titles and marks, the cursor, the frames' lines, and the two grounds panels and controls are filled with. |
| `hp`, `mp`, `tp` | The bars' labels and the numbers that take a bar's colour. |
| `dim`, `unfocused` | The tint of an icon or row that can't be used, and of a cursor's row while the keys are elsewhere. |
| `outline` | The dark line round knobs, map dots and the lock's bar. |
| `frame_inner`, `frame_highlight`, `frame_edge`, `frame_shadow`, `pin_shadow` | The line-drawn window borders' highlights and shadows, and a pinned chat line's shadow. |
| `row_hover`, `row_soft`, `row_soft_hover`, `row_soft_off`, `row_bevel_top`, `row_bevel_bottom`, `row_bevel_hover_top`, `row_bevel_hover_bottom`, `row_bevel_off_top`, `row_bevel_off_bottom`, `row_bevel_light`, `row_bevel_dark` | The grounds of the line-drawn row styles. |
| `tab_ink`, `phrase` | A chat tab's unread count, and an auto-translate phrase in the chat line. |
| `status_cursor`, `capped` | The cursor's box on a status icon, and the experience bar when capped. |
| `pointer_idle`, `pointer_far` | The pointer over a list while the keys are elsewhere, and on a target out of range. |
| `link_good`, `link_fair` | The network meter's good and fair levels (poor is `hp`). |
| `map_me`, `list_player`, `list_npc`, `list_monster` | Your arrow on the maps, and the nearby list's kinds. |
| `timer_long`, `timer_mid`, `timer_short`, `timer_out` | A timer's bar by the time left: 30 seconds or more, 20, 10, less. |
| `flat_hp`, `flat_mp`, `flat_tp`, `flat_cast`, `flat_experience`, `flat_recast` | A mod's `hud.bar` of a kind the pack has no gauge for. |

A colour may carry an alpha; the highlights and shadows are mostly alpha over white or black.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The colour's name. |
| `colour` | `{r, g, b, a}` or `false` | yes | 0..255 each, `a` defaults to 255; `false` gives the colour back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors** An unknown name: `no colour "..." (ui.skin.list() names them)`.

**Example**

```lua
ui.skin.colour("text", {235, 235, 235})
ui.skin.colour("gold", {140, 200, 255})
```

## `ui.skin.frame`

```lua
ui.skin.frame(name, frame)
```

Changes one of the modern UI's window frames: `"window_normal"` (most panels), `"window_focused"` (the panel with the
keys), `"window_inactive"`, `"window_alert"` (the locked-on target) and `"window_tooltip"`. A frame is a border drawn
over a vertical gradient. Give a new border, new colours for the gradient's top and bottom, or both; what you leave
out stays the pack's.

The border PNG is a square that stands for the frame's `size`, whose corners (`corner` logical pixels square) are
drawn as they are, and whose middle strips between them are tiled along the edges. Leave its inside transparent: the
gradient shows through it, starting `inset` logical pixels in from the frame's edge. A border laid out as the pack's
(`ui.skin.list().frames` gives its `size` and `corner`) needs no geometry; one drawn to another layout gives its own
`size`, `corner` and `inset`, and the PNG may be any resolution (twice the logical size is the pack's).

The border shows in the `pack` border style. In the line-drawn styles ([`ui.skin.style`](#uiskinstyle)) a window is
a line round a fill, and the fill is the middle of this gradient.

The retail windows that have no modern counterpart are drawn in `window_normal`'s frame: your border with its
geometry in the `pack` style (stretched along the edges there, not tiled), the line and fill in the others.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The frame's name. |
| `frame` | `table` or `false` | yes | `{path, game, ground, top, bottom, size, corner, inset}`; `false` gives the frame back. |

**`frame` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `path` | `string` | the pack's border | A PNG in your mod's folder. |
| `game` | `integer` or `true` | none | In place of `path`: one of the game's own eight window styles, 1 to 8 in the order of the game's files, or `true` for the one the player has chosen. The client makes the border from the style's corner and edge pieces as the game draws them (a style may leave some edges out), with their geometry (`size` 72, `corner` 24, `inset` 0), drawn at the size the classic interface draws them (a texture pixel to one of its pixels, whatever the modern interface's size setting), and takes `top` and `bottom` from the style's background where you give none. Read from the player's game files, as a `game` sprite is. |
| `ground` | `boolean` | `false` | With `game`: fill the inside with the style's own background, its texture repeated under the colours the game shades it with from top to bottom, in place of the gradient. It is opaque (the game draws most styles see-through; here the Panel Opacity setting alone says how see-through a window is). Where a window is drawn without it (the line-drawn border styles, the retail windows under Modern), `top` and `bottom` fill it as before. |
| `top` | `{r, g, b, a}` | the pack's | The inside's colour at the top. |
| `bottom` | `{r, g, b, a}` | the pack's | The inside's colour at the bottom. |
| `size` | `number` | the pack's | The side of the square the border PNG stands for, in logical pixels. More than twice `corner`, 1024 at most. |
| `corner` | `number` | the pack's | The side of the border's corners, 1 at least. |
| `inset` | `number` | the pack's | How far in from the frame's edge the inside starts, 0 to `corner`. |

The window opacity setting still applies over these colours.

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no frame "..." (ui.skin.list() names them)`.
- `ground` without `game`: `ground is a game window style's: give game too`.
- A geometry that can't be drawn: `a frame's size is more than twice its corner (1 at least), and its inset 0 to the corner`.

**Example**

```lua
ui.skin.frame("window_normal", {path = "frames/plain.png", top = {30, 30, 36, 240}, bottom = {12, 12, 16, 240}})
ui.skin.frame("window_focused", {path = "frames/plain_lit.png"})

-- The game's own window frame, a little less see-through than the game draws it.
events.on("login", function()
  ui.skin.frame("window_normal", {game = true, top = {16, 16, 48, 200}, bottom = {24, 20, 80, 200}})
end)
```

## `ui.skin.metric`

```lua
ui.skin.metric(name, value)
```

Sets one of the modern UI's sizes. Every panel reads them, so the whole interface changes at once: smaller text and
less room inside the windows make a compact interface, larger ones a roomy one. A panel's contents follow the text
(a row is as tall as its text needs, a column as wide), but widths written for the standard sizes stay, so very
large text can crowd a window.

| Name | Standard | Range | What it sizes |
| --- | --- | --- | --- |
| `text` | 16 | 8 to 40 | Body text, in points. |
| `title` | 18 | 8 to 48 | Window titles and headings. |
| `small` | 14.5 | 6 to 36 | Small print: buttons, notes, tooltips. |
| `pad` | 1 | 0 to 3 | The room between a window's frame and its contents, as a share of the standard room. |
| `radius` | 6 | 0 to 16 | The corner radius of the line-drawn window borders ([`ui.skin.style`](#uiskinstyle)). |
| `line` | 1 | 0 to 4 | Their line's width. |
| `rows` | 1 | 0.6 to 2 | The height of list rows, buttons and tabs, as a share of the standard height. |
| `target` | 0 | 0 to 64 | The least height of anything pressed (a row, a button, a tab, a chip), in points; 0 is none. A thin row (a bar, a rule) is at most doubled. A skin for a touch screen gives `rows` 1.5 and `target` 44. |

These are sizes inside the interface: the player's Interface Size setting still scales everything.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The metric's name. |
| `value` | `number` or `false` | yes | The size; `false` gives it back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no metric "..." (ui.skin.list() names them)`.
- A value outside the range: `metric "text" is 8 to 40, not 400`.

**Example**

```lua
-- A compact interface.
ui.skin.metric("text", 14)
ui.skin.metric("title", 15.5)
ui.skin.metric("small", 12.5)
ui.skin.metric("pad", 0.6)
```

## `ui.skin.style`

```lua
ui.skin.style(what, name)
```

Picks how the modern UI draws its window borders, its list rows or its tabs, and whether its panels keep out of a screen's rounded corners. The first style of each is the client's own: for the first three it draws the pack's art (or
yours: `ui.skin.frame`, `ui.skin.sprite`); the others are drawn with lines and fills in the palette's colours, so a
skin with no art of its own can still change the whole look.

| `what` | Styles |
| --- | --- |
| `"borders"` | `pack` (the framed windows, the standard), `hairline` (a thin line, gently rounded), `gilt` (gold rules along the top and bottom), `corners` (a faint line with gold marks at the corners), `shadow` (no line: a soft shadow and a light top edge). |
| `"rows"` | `framed` (the pack's row art), `hairline` (lines between rows, the cursor a band), `soft` (rounded rows), `gilt` (bare rows, the cursor between two gold rules; the standard), `bevel` (raised rows). |
| `"tabs"` | `raised` (each tab a box with rounded top corners, the open one taller; the standard), `underline` (the labels alone on the baseline, a gold rule under the open one). |
| `"corners"` | `ignore` (the standard), `avoid` (on a screen with rounded corners a panel still at the place the client or a skin gave it is moved out of a corner it would stand in, a panel along the whole bottom edge is framed to the glass's corners in the line-drawn border styles, and the chat window keeps a little more room under its text; a panel the player has placed stays where it was put. The client knows the screen's radius; a desktop's window has none, so there this changes nothing). |

The line-drawn borders take their line from the `bronze`, `focus` and `hp` colours, their fill from the frame's
colours ([`ui.skin.frame`](#uiskinframe)'s `top` and `bottom`), and their corner radius and line width from the
`radius` and `line` [metrics](#uiskinmetric). The rows' grounds are the palette's `row_...` colours.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `what` | `string` | yes | `"borders"`, `"rows"`, `"tabs"` or `"corners"`. |
| `name` | `string` or `false` | yes | The style's name; `false` gives it back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- Something other than those four: `no style "..." (ui.skin.list() names them)`.
- An unknown style: `rows are framed, hairline, soft, gilt, bevel, not "..."`.

**Example**

```lua
-- Flat windows: a thin line round one colour.
ui.skin.style("borders", "hairline")
ui.skin.style("rows", "hairline")
ui.skin.frame("window_normal", {top = {20, 33, 44, 224}, bottom = {20, 33, 44, 224}})
ui.skin.metric("radius", 4)
```

## `ui.skin.font`

```lua
ui.skin.font(slot, path)
```

Fills one of the modern UI's font slots with a TrueType or OpenType file from your mod's folder. Every panel, and
every mod's window, draws its text in these slots:

| Slot | Bundled face | What is set in it |
| --- | --- | --- |
| `body` | Fira Sans | Most text. |
| `strong` | Fira Sans SemiBold | Titles, names, the text that stands out. |
| `label` | Inter Bold Italic | The bars' labels and numbers, and the party's names. |
| `name` | Inter SemiBold | The names of party members out of the zone. |
| `mono` | JetBrains Mono | Logs and other fixed-width text. |

The bundled face stays behind yours: a glyph your file lacks is drawn in it, and Japanese text in the system's
Japanese font as before. Ship only fonts whose licence lets you (the bundled ones are under the SIL Open Font
License). The text sizes are [`ui.skin.metric`](#uiskinmetric)'s.

The retail windows that have no modern counterpart draw their text in the client's own Inter and do not change.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `slot` | `string` | yes | The slot's name. |
| `path` | `string` or `false` | yes | A `.ttf` or `.otf` file in your mod's folder; `false` gives the slot back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown slot: `no font "..." (ui.skin.list() names them)`.
- A file outside your mod's folder or missing: the file's error.
- A file that is not a font: `...: not a TrueType or OpenType font`.

**Example**

```lua
ui.skin.font("body", "fonts/Lato-Regular.ttf")
ui.skin.font("strong", "fonts/Lato-Bold.ttf")
```

## `ui.skin.list`

```lua
ui.skin.list() -> table
```

What can be changed.

**Returns** `table`, never nil:

| Field | Type | Description |
| --- | --- | --- |
| `sprites` | `table<string, {w, h}>` | Every sprite by name, with its size in logical pixels. |
| `colours` | `string[]` | The palette's colour names. |
| `frames` | `table<string, {size, corner}>` | Every window frame by name, with its size and corner in logical pixels. |
| `metrics` | `table<string, {standard, min, max}>` | Every metric by name, with its standard value and range. |
| `fonts` | `string[]` | The font slots' names. |
| `styles` | `table<string, string[]>` | The styles of `"borders"`, `"rows"`, `"tabs"` and `"corners"`. |
| `panels` | `table<string, table<string, {type, min, max, forms, what}>>` | Every panel's properties ([`ui.skin.panel`](#uiskinpanel)): `type` is `"boolean"`, `"number"` (with `min` and `max`) or `"form"` (with `forms`, the names), and `what` says what it is. |

**Example**

```lua
for name, s in pairs(ui.skin.list().sprites) do
  if name:find("^gauges/") then print(name, s.w, s.h) end
end
```

## `ui.skin.panel`

```lua
ui.skin.panel(panel, properties)
```

Sets how one of the HUD's panels is drawn while your mod is loaded. Each property is one thing about one panel, and
each stands alone: a narrower party window, rows without numbers, no title row. The client never changes any of
them by itself, whatever the screen: a layout for a small screen is a skin that sets them.

A call says everything your mod wants of that panel: a property the table leaves out is given back. Another mod's
properties of the same panel stay, and where two mods set the same one the newest wins.

| Panel | Property | Type | The client's own | What it is |
| --- | --- | --- | --- | --- |
| `party` | `width` | number, 120 to 600 | 340 | The window's width in points. |
| `party` | `row` | number, 32 to 120 | 60 (an alliance's 50) | A row's height. With numbers a row is never under the client's own; without them it is this, or 40. |
| `party` | `title` | boolean | `true` | The title row ("Party", "5 / 6"). |
| `party` | `rest` | boolean | `true` | The rest tick's strip. |
| `party` | `experience` | boolean | `true` | The experience bar on the frame's top line (it needs the frame). |
| `party` | `frame` | boolean | `true` | One framed window. `false`: no window, each row a plate of its own with the world showing between them. |
| `party` | `numbers` | boolean | `true` | A row's HP, MP and TP numbers, its sub job and its status icons. `false`: the job, the name, and thin HP and MP bars; a member elsewhere has the zone's name under the name. |
| `party` | `own` | boolean | `true` | Your own row in the list. `false` for a skin that shows your HP, MP and TP elsewhere; alone, the list is then not drawn. |
| `target` | `form` | `"window"`, `"plate"` | `"window"` | The window, or a plate of one line (the name, the distance and HP percent) over a thin bar, the cast under it. |
| `target` | `width` | number, 160 to 600 | 340 | Its width in points (a plate is never wider than the screen). |
| `where` | `form` | `"panel"`, `"line"` | `"panel"` | The location panel with its compass, or one line (zone, grid, weather, time, day) on the top row, left of the network box. |
| `network` | `form` | `"full"`, `"meter"` | `"full"` | The network box with its sent and received figures, or the meter and percentage alone. |
| `status` | `form` | `"panel"`, `"icons"` | `"panel"` | Your status icons in their panel, or the icons alone along the top row, as many to a row as fit before the location line. |
| `vitals` | `shown` | boolean | `false` | Your HP, MP and TP as a strip of three bars over the chat window, as well as your row. |
| `macro bar` | `shown` | boolean | `false` | The macro bar: both macro palettes of the open set kept up over the chat window (Ctrl's row over Alt's), a click or tap running the macro as its key does. A held palette takes its place. |
| `macro bar` | `held` | boolean | `false` | A held macro palette (Ctrl, Alt, a controller's triggers) drawn as the macro bar's one row, in place of over the chat window. |
| `combat` | `width` | number, 160 to 600 | 270 (360 with suggestions) | The battle menu's width in points. |
| `combat` | `title` | boolean | `true` | The title row ("Battle" or "Commands", and the target's name). |
| `combat` | `suggestions` | number, 0 to 16 | all | The most rows of a mod's (the `battle_rows` slot of [ui.native](ui.native.md), the Battle Suggestions mod's) the menu shows above its commands: the first ones are kept, and 0 shows none. |
| `combat` | `columns` | number, 1 to 4 | 1 | How many columns the commands stand in: down the first, then down the next. A label is cut to its column. The suggestions keep the menu's whole width. Up and Down walk the commands in their order as before; Left and Right move to the column at that side, and Right does a command's own (Magic's list, Disengage's swap) only from the last column. |
| `command` | `width` | number, 160 to 600 | 250 | The main menu's width in points. |
| `command` | `title` | boolean | `true` | The title row. Without it, on a narrow screen, the row that goes back names the open category. |
| `command` | `columns` | number, 1 to 4 | 1 | How many columns the rows stand in: down the first, then down the next. Up and Down walk them in their order as before; Left and Right move to the column at that side, and open a category or go back only at the menu's edge. A submenu beside the menu stays one column. |

The battle menu's rows take the `rows` and `target` metrics ([`ui.skin.metric`](#uiskinmetric)), as the main
menu's do. The party properties reach the alliance windows too. Where a panel stands is not a property: see
[`ui.skin.place`](#uiskinplace).

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `panel` | `string` | yes | `"party"`, `"target"`, `"where"`, `"network"`, `"status"`, `"vitals"`, `"macro bar"`, `"combat"` or `"command"`. |
| `properties` | `table` or `false` | yes | The properties to set; `false` gives them all back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- A panel with no properties: `no panel with properties "..." (ui.skin.list() names them)`.
- An unknown property: `party has no property "..." (width, row, ...)`.
- A value of the wrong kind or out of range: `party.width is a number, 120 to 600`.

**Example**

```lua
-- A narrow party list for a small screen: plates in place of a window, names over thin bars, and your own
-- HP, MP and TP as a strip over the chat window in place of your row.
ui.skin.panel("party", {width = 144, row = 40, title = false, rest = false, experience = false,
                        frame = false, numbers = false, own = false})
ui.skin.panel("vitals", {shown = true})
```

## `ui.skin.place`

```lua
ui.skin.place(panel, place)
```

Says where one of the modern UI's panels stands until the player moves it: the place the client would have given
it is replaced by yours while your mod is loaded. The player can still drag the panel, and a place they have saved
comes before yours, so this suits a layout for a kind of screen. To hold a panel at a point whatever the player
does, or to scale or fade it, use [`ui.native.place`](ui.native.md#uinativeplace).

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `panel` | `string` | yes | A panel that moves, from `ui.native.panels()`. |
| `place` | `table` or `false` | yes | `{x, y, bottom, on, gap, dx}`; `false` gives the place back. |

**`place` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `x` | `number` | `0` | Its left edge as a share of the screen's width, 0 to 1; below zero its right edge, counted from the right (`-0.03`: 3% in from it). |
| `y` | `number` | `0` | Its top edge as a share of the screen's height, 0 to 1. |
| `bottom` | `number` | `0` | For the panels that grow upward (`chat`, `party`): its bottom edge as a share of the screen's height, in place of `y`. |
| `on` | `string` | none | In place of `x` and `y`: the panel it stands on (a panel that moves, or `vitals` or `macro bar`). |
| `gap` | `number` | `4` | With `on`: the points between the two. |
| `dx` | `number` | `0` | With `on`: how far right of the other's left edge, in points. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- A panel that does not move, or an unknown one: `no panel to place "..." (ui.skin.list() names them)`.
- A share outside its range: `x is a share of the screen, -1 to 1, not ...`.

**Example**

```lua
-- A small screen: the party list on the left edge above the chat window, the target near the top's middle.
ui.skin.place("party", {x = 0.004, bottom = 0.6})
ui.skin.place("target", {x = 0.28, y = 0.2})
```

## `ui.skin.reset`

```lua
ui.skin.reset()
```

Gives back every sprite, colour, frame, metric, font, style, panel property and place your mod changed (other mods' changes stay). Unloading your mod does the
same.

**Returns** nothing.
