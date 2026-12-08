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
| [`ui.skin.metric(name, value)`](#uiskinmetric) | Sets a size: the text's, or the room inside a window. |
| [`ui.skin.font(slot, path)`](#uiskinfont) | Fills a font slot with a font file from your mod's folder. |
| [`ui.skin.list()`](#uiskinlist) | The names of every sprite, colour, frame, metric and font slot you can change. |
| [`ui.skin.reset()`](#uiskinreset) | Gives back everything your mod changed. |

## `ui.skin.sprite`

```lua
ui.skin.sprite(name, path)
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
| `path` | `string` or `false` | yes | A PNG in your mod's folder; `false` gives the sprite back. |

**Returns** nothing.

**Needs** the `ui.native` permission.

**Errors**
- An unknown name: `no sprite "..." (ui.skin.list() names them)`.
- A file outside your mod's folder, missing, or not a PNG: the file's error.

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

Gives back every sprite, colour, frame, metric and font your mod changed (other mods' changes stay). Unloading your mod does the
same.

**Returns** nothing.
