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
| [`ui.skin.sprite(name, path)`](#uiskinsprite) | Replaces a sprite with a PNG from your mod's folder. |
| [`ui.skin.colour(name, colour)`](#uiskincolour) | Sets a palette colour. |
| [`ui.skin.frame(name, frame)`](#uiskinframe) | Changes a window frame's border and its inside's colours. |
| [`ui.skin.metric(name, value)`](#uiskinmetric) | Sets a size: the text's, the room inside a window, or the rows'. |
| [`ui.skin.style(what, name)`](#uiskinstyle) | Keeps the panels out of a screen's rounded corners. |
| [`ui.skin.panel(panel, properties)`](#uiskinpanel) | Sets how one HUD panel is drawn: its width, its rows, which parts it shows, its form. |
| [`ui.skin.place(panel, place)`](#uiskinplace) | Says where a panel stands until the player moves it. |
| [`ui.skin.list()`](#uiskinlist) | The names of every sprite, colour, frame, metric, style and panel property you can change. |
| [`ui.skin.reset()`](#uiskinreset) | Gives back everything your mod changed. |

## `ui.skin.sprite`

```lua
ui.skin.sprite(name, path)
ui.skin.sprite(name, {path = ..., slice = ...})
ui.skin.sprite(name, {game = ..., index = ..., tint = ..., slice = ...})
```

Replaces one of the modern UI's sprites with a PNG from your mod's folder, or with a sprite of the game's own
interface art read from the player's game files. The sprite keeps its size on screen and its
nine-slice insets (the borders of a sprite that stretches, such as a bar or a row), so the PNG only has to be drawn at
the sprite's proportions: `ui.skin.list().sprites[name]` gives its size in logical pixels, and the pack's art is
twice that. A bar is drawn as two sprites, `gauges/<kind>_empty` and `gauges/<kind>_full` (the full one cut at the
bar's value).

A table gives the picture and how it stretches:

- `path`: a PNG in your mod's folder, as the string form.
- `game` and `index`: sprite `index` of the game's sprite library `game` (such as `"menu    windowps"`), as
  [`hud.image`](hud.md) takes them, read from the player's game files as one picture. Its cells are drawn where the
  game puts them, so a sprite of several pieces, or of a piece turned on its side, comes out whole. Game art is drawn
  unfiltered, its pixels kept square. Like `hud.image`'s `game`, it can only be set
  [in the mod phase](hud.md) with a character in the world (while the mod loads, in an event, command or bind
  handler, or a coroutine); in the lobby, or in a filter or packet hook, it raises. A skin that loads in the lobby
  sets it on the `login` event. A sprite of the window style's library is the style in use when you call it.
- `tint`: `{red, green, blue}`, each 0 to 4, multiplying the game sprite's colours (1 leaves a channel as it is).
  The game draws one piece of art in several colours this way.
- `slice`: `{left, top, right, bottom}` in the sprite's logical pixels, its own nine-slice insets in place of the
  pack's: the parts at the ends that keep their size while the middle stretches. The game's pieces are not cut as
  the pack's, so a game sprite that stretches usually needs one.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The sprite's name, such as `"gauges/hp_full"`, `"jobs/war"` or `"controls/list_row_selected"`. |
| `path` | `string`, `table` or `false` | yes | A PNG in your mod's folder, a table (above), or `false` to give the sprite back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no sprite "..." (ui.skin.list() names them)`.
- A file outside your mod's folder, missing, or not a PNG: the file's error.
- A table with both `path` and `game`, `index` without `game`, `game` without an `index` of 0 or more, or neither:
  what it is missing.
- A `tint` not three numbers from 0 to 4, a `slice` not four numbers of 0 or more.
- A game sprite outside the mod phase: `the game's UI data is not available here (only in the mod phase)`; one the
  library does not have: `no game sprite N in "..."`.

**Example**

```lua
-- Your job icons.
for _, job in ipairs({"war", "mnk", "whm", "blm", "rdm", "thf"}) do
  ui.skin.sprite("jobs/" .. job, "jobs/" .. job .. ".png")
end

-- The game's own HP bar: its trough (72 pixels with caps of 4 that do not stretch; the bar is 192 logical pixels
-- long) and its fill, red as the game draws it.
events.on("login", function()
  local cap = 4 * 192 / 72
  ui.skin.sprite("gauges/hp_empty", {game = "menu    windowps", index = 38, slice = {cap, 0, cap, 0}})
  ui.skin.sprite("gauges/hp_full", {game = "menu    windowps", index = 97})
end)
```

## `ui.skin.colour`

```lua
ui.skin.colour(name, colour)
```

Sets one of the modern UI's palette colours. Text, titles, bars' numbers, cursors and the kit's widgets take their
colours from the palette: `"text"` (most text), `"muted"` (quiet text), `"gold"` (titles), `"focus"` (the keyboard
cursor's colour), `"hp"`, `"mp"`, `"tp"` and the rest that `ui.skin.list().colours` names.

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

The border PNG is laid out as the pack's: a square that stands for the frame's `size` (`ui.skin.list().frames`), whose
corners (`corner` logical pixels square) are drawn as they are, and whose middle strips between them are tiled along
the edges. Leave its inside transparent: the gradient shows through it. Frames apply in the pack's border style
(Settings > Interface); the other border styles draw their lines.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The frame's name. |
| `frame` | `table` or `false` | yes | `{path, top, bottom}`; `false` gives the frame back. |

**`frame` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `path` | `string` | the pack's border | A PNG in your mod's folder. |
| `top` | `{r, g, b, a}` | the pack's | The inside's colour at the top. |
| `bottom` | `{r, g, b, a}` | the pack's | The inside's colour at the bottom. |

The window opacity setting still applies over these colours.

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors** An unknown name: `no frame "..." (ui.skin.list() names them)`.

**Example**

```lua
ui.skin.frame("window_normal", {path = "frames/plain.png", top = {30, 30, 36, 240}, bottom = {12, 12, 16, 240}})
ui.skin.frame("window_focused", {path = "frames/plain_lit.png"})
```

## `ui.skin.metric`

```lua
ui.skin.metric(name, value)
```

Sets one of the modern UI's sizes over the theme's (its `[sizes]`, see [Modern UI themes](../../modern-ui-themes.md)):
the theme picked in Settings keeps its look, and your mod sets how large it is drawn. Every panel reads them, so the
whole interface changes at once: smaller text and less room inside the windows make a compact interface, larger ones
a roomy one. A panel's contents follow the text
(a row is as tall as its text needs, a column as wide), but widths written for the standard sizes stay, so very
large text can crowd a window.

| Name | Standard | Range | What it sizes |
| --- | --- | --- | --- |
| `ui` | 16 | 6 to 64 | Body text, in points. |
| `title` | 18 | 6 to 64 | Window titles and headings. |
| `small` | 14.5 | 6 to 64 | Small print: buttons, notes, tooltips. |
| `pad` | 1 | 0 to 3 | The room between a window's frame and its contents, as a share of the standard room. |
| `rows` | 1 | 0.6 to 2 | List rows', buttons' and tabs' heights, as a share of the ones their windows were drawn for. |
| `target` | 0 | 0 to 64 | The least height of anything pressed, in points; 0 is none. A thin row (a bar, a rule) is at most doubled. |

The standard value is Bronze's; a theme may set its own. These are sizes inside the interface: the player's Interface
Size setting still scales everything. The sizes stay when the player picks another theme.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | `string` | yes | The metric's name. |
| `value` | `number` or `false` | yes | The size; `false` gives back the theme's. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no metric "..." (ui.skin.list() names them)`.
- A value outside the range: `metric "ui" is 6 to 64, not 400`.

**Example**

```lua
-- A compact interface.
ui.skin.metric("ui", 14)
ui.skin.metric("title", 15.5)
ui.skin.metric("small", 12.5)
ui.skin.metric("pad", 0.6)

-- Rows and buttons a finger hits surely.
ui.skin.metric("rows", 1.5)
ui.skin.metric("target", 44)
```

## `ui.skin.style`

```lua
ui.skin.style(what, name)
```

Picks a layout style. There is one, `"corners"`: whether the panels keep out of a screen's rounded corners. How the
windows, rows and tabs look is the theme's (see [Modern UI themes](../../modern-ui-themes.md)), not a mod's.

| `what` | Styles |
| --- | --- |
| `"corners"` | `ignore` (the standard), `avoid` (on a screen with rounded corners a panel still at the place the client or a skin gave it is moved out of a corner, the chat and party windows on the bottom edge stay there, a window along that edge is framed to the glass, and the chat line has a little more room under it; a desktop window has no rounded corners, so there it changes nothing) |

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `what` | `string` | yes | `"corners"`. |
| `name` | `string` or `false` | yes | The style's name; `false` gives it back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- Something other than `"corners"`: `no style "..." (ui.skin.list() names them)`.
- An unknown style: `corners are ignore, avoid, not "..."`.

**Example**

```lua
ui.skin.style("corners", "avoid")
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
| `styles` | `table<string, string[]>` | The styles of `"corners"`. |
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
| `chat` | `width` | number, -4000 to 4000 | most of the screen (all of one under 700 wide) | The chat window's width in points, no narrower than 240 and no wider than the screen, until the player sizes it. Under 0 it is the screen's width less that much (what a phone's camera takes at its side is not counted), which leaves room for a panel beside it. |
| `chat` | `lines` | number, 1 to 24 | eight or nine | The lines of text the chat window holds at its fullest, until the player sizes it. |
| `target` | `form` | `"window"`, `"plate"` | `"window"` | The window, or a plate of one line (the name, the distance and HP percent) over a thin bar, the cast under it. |
| `target` | `width` | number, 120 to 600 | 340 | Its width in points (a plate is never wider than the screen). A plate under 240 is drawn as a slim party row is: the name, the HP bar with its percent beside it, and room under them for a cast's bar and name. |
| `where` | `form` | `"panel"`, `"line"` | `"panel"` | The location panel with its compass, or one line (zone, grid, weather, time, day) on the top row, left of the network box. |
| `network` | `form` | `"full"`, `"meter"` | `"full"` | The network box with its sent and received figures, or the meter and percentage alone. |
| `status` | `form` | `"panel"`, `"icons"` | `"panel"` | Your status icons in their panel, or the icons alone along the top row, as many to a row as fit before the location line. |
| `vitals` | `shown` | boolean | `false` | Your HP, MP and TP as a strip of three bars over the chat window, as well as your row. |
| `macro bar` | `shown` | boolean | `false` | The macro bar: both macro palettes of the open set kept up over the chat window (Ctrl's row over Alt's), a click or tap running the macro as its key does. A held palette takes its place, and it is hidden during an event. |
| `macro bar` | `button` | boolean | `false` | On the iOS build only (no other lists it): a round button at the screen's right that shows and hides the macro bar, over what `shown` says, until the skin takes the button away. |
| `macro bar` | `held` | boolean | `false` | A held macro palette (Ctrl, Alt, a controller's triggers) drawn as the macro bar's one row, in place of over the chat window. |
| `macro bar` | `labels` | boolean | `true` | Each row's Ctrl or Alt label. Without them their column holds an arrow on each row that turns the macro set, up on Ctrl's row for the previous set and down on Alt's for the next, as the held palette's Up and Down keys do (none on a held palette's one row). |
| `combat` | `width` | number, 160 to 4000 | 270 (360 with suggestions) | The battle menu's width in points (never wider than the screen). |
| `combat` | `title` | boolean | `true` | The title row ("Battle" or "Commands", and the target's name). |
| `combat` | `slim` | boolean | `false` | The least height for its rows: no "Suggested" heading over a mod's rows, a few points of room over and under them all, and a command as low as the `target` metric lets it be (34 points without one) whatever `rows` is. |
| `combat` | `suggestions` | number, 0 to 16 | all | The most rows of a mod's (the `battle_rows` slot of [ui.native](ui.native.md), the Battle Suggestions mod's) the menu shows above its commands: the first ones are kept, and 0 shows none. |
| `combat` | `columns` | number, 1 to 4 | 1 | How many columns the commands stand in: down the first, then down the next, spread evenly (six in four columns: 2, 2, 1, 1). A label is cut to its column. The suggestions have columns of their own (`suggestion_columns`). With more than one, the arrow keys go by the cells on the screen, suggestions and commands alike: Up and Down to the line over or under (the last and the first are neighbours), Left and Right to the cell beside, and past a line's end to the next line's first cell or the line before's last. Right's own on a command (Magic's list, Disengage's swap) is then only its arrow's, clicked or tapped; with everything in one column it is the key's as before. |
| `combat` | `rows` | number, 0 to 16 | 0 | The most rows of commands shown (with `columns`), 0 for all. When there are more, the last cell reads More and opens the rest under the first ones, which stay where they are. The cursor stops on More and Less like on any cell, and Enter presses them. |
| `combat` | `suggestion_columns` | number, 1 to 4 | 1 | How many columns the suggestions stand in, read across: the first and second side by side, the third under the first. The arrow keys go as in `columns`; Enter opens a family's spells, and so does Right with everything in one column. |
| `command` | `width` | number, 160 to 600 | 250 | The main menu's width in points. |
| `command` | `title` | boolean | `true` | The title row. Without it, on a narrow screen, the row that goes back names the open category. |
| `command` | `columns` | number, 1 to 4 | 1 | How many columns the rows stand in: down the first, then down the next. With more than one, the arrow keys go by the cells on the screen as in `combat`, and only move: Enter or a click opens a category. In a category that has the menu's place (a narrow screen) the row that goes back is a cell too. A submenu beside the menu stays one column, where Left goes back. |

`chat`, `party`, `target`, `vitals`, `macro bar`, `cast`, `pending`, `combat` and `status` also take `locked` (boolean, the
client's own `false`): the panel stands where the skin or the client puts it, at the size they give it, and the player
cannot drag or size it, in `/uiedit` either. What is on it still takes clicks. A place saved before is not used while the
panel is locked, and is back when it is not. A panel held to a locked one (the focus target on the target) stays with it.

The battle menu's rows take the `rows` and `target` metrics ([`ui.skin.metric`](#uiskinmetric)), as the main
menu's do. The party properties reach the alliance windows too. Where a panel stands is not a property: see
[`ui.skin.place`](#uiskinplace).

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `panel` | `string` | yes | `"party"`, `"chat"`, `"target"`, `"where"`, `"network"`, `"status"`, `"vitals"`, `"macro bar"`, `"cast"`, `"pending"`, `"combat"` or `"command"`. |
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
comes before yours, so this suits a layout for a kind of screen. A place has the shape the layout editor
(`/uiedit`) saves: a point on the screen, or an anchor holding the panel to another, which it then follows as that
one moves, grows or folds away. To hold a panel at a point whatever the player does, or to scale or fade it, use
[`ui.native.place`](ui.native.md#uinativeplace).

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `panel` | `string` | yes | A panel that moves, from `ui.native.panels()`, or `vitals` or `macro bar`. |
| `place` | `table` or `false` | yes | `{x, y, bottom}`, `{anchor = {to, from, at, off}}` or `{on, gap, dx}`; `false` gives the place back. |

**`place` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `x` | `number` | `0` | Its left edge as a share of the screen's width, 0 to 1; below zero its right edge, counted from the right (`-0.03`: 3% in from it). |
| `y` | `number` | `0` | Its top edge as a share of the screen's height, 0 to 1. |
| `bottom` | `number` | `0` | For the panels that grow upward (`chat`, `party`): its bottom edge as a share of the screen's height, in place of `y`. |
| `anchor` | `table` | none | In place of `x` and `y`: held to another panel (below). |
| `on` | `string` | none | Short for the anchor most panels have: standing on panel `on`, its bottom left over that one's top left. |
| `gap` | `number` | `4` | With `on`: the points between the two. |
| `dx` | `number` | `0` | With `on`: how far right of the other's left edge, in points. |

**`anchor` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `to` | `string` | (needed) | The panel it is held to (a panel that moves, `vitals`, `macro bar`, or `network`, the box at the top right). |
| `from` | `{x, y}` | `{0, 0}` | The point on this panel that is held, as shares of its width and height (`{0, 1}`: its bottom left). |
| `at` | `{x, y}` | `{0, 0}` | The point on the other panel it is held to, the same way (`{1, 0}`: its top right). |
| `off` | `{x, y}` | `{0, 0}` | Points from that point to this panel's (`{4, 0}`: 4 to the right). |

`{on = "chat", gap = 4}` is `{anchor = {to = "chat", from = {0, 1}, at = {0, 0}, off = {0, -4}}}`.

The `vitals` strip and the `macro bar` stand on the chat window, the bar on the strip. Standing the strip on the bar
(`ui.skin.place("vitals", {on = "macro bar", gap = 0})`) turns the two round: the bar is then on the chat window, with
no place of its own needed.

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- A panel that does not move, or an unknown one: `no panel to place "..." (ui.skin.list() names them)`.
- A share outside its range: `x is a share of the screen, -1 to 1, not ...`.
- Both `anchor` and `on`: `a place takes anchor or on, not both`.
- An anchor with no `to`, or one to a panel that does not move: `an anchor needs to`, `no panel to hold to "..."`.
- An anchor's `from` or `at` not two shares from 0 to 1, or `off` not two numbers: `anchor from is {x, y}, ...`.

**Example**

```lua
-- A small screen: the party list on the left edge above the chat window, the target near the top's middle.
ui.skin.place("party", {x = 0.004, bottom = 0.6})
ui.skin.place("target", {x = 0.28, y = 0.2})
-- The cast bar under the target, its top left 6 points under the target's bottom left.
ui.skin.place("cast", {anchor = {to = "target", from = {0, 0}, at = {0, 1}, off = {0, 6}}})
```

## `ui.skin.reset`

```lua
ui.skin.reset()
```

Gives back every sprite, colour, frame, metric, style, panel property and place your mod changed (other mods' changes stay). Unloading your mod does the
same.

**Returns** nothing.
