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
| [`ui.skin.list()`](#uiskinlist) | The names of every sprite, colour and frame you can change. |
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

**Example**

```lua
for name, s in pairs(ui.skin.list().sprites) do
  if name:find("^gauges/") then print(name, s.w, s.h) end
end
```

## `ui.skin.reset`

```lua
ui.skin.reset()
```

Gives back every sprite, colour and frame your mod changed (other mods' changes stay). Unloading your mod does the
same.

**Returns** nothing.
