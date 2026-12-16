## Layout mods: panel forms and places (ours, 2026-12-15)
Nothing of retail's is claimed: the modern interface and its mod API are ours. Written first 2026-12-07 as Compact
Party, a Macro Bar and the compact top row, each a setting; here every piece is a property a mod sets, and the
client takes none by itself.
- `ui.skin.panel(panel, props)` (`hud::PROPS`, `HudLook::from_props`, `Modern::set_hud`): party, target, where,
  network, status, vitals, macro bar, combat and command, each property standing alone; a property left out of a
  call is given back. `ui.skin.list().panels` names them.
- `ui.skin.place(panel, place)` takes the place shape `modern_places` saves (`config::ModernPlace`): `{x, y,
  bottom}`, `{anchor = {to, from, at, off}}` (`ModernAnchor`), or `{on, gap, dx}` for `ModernAnchor::on`.
  `default_place` reads a mod's (`SKIN_PLACES`) before its own; a saved place still comes first. Tested in
  `native_panels_and_skin` (both shapes and their errors).
- The macro bar (macros.rs `macro_bar`) is hidden during an event (`event::active`, as the favourites strip and the
  mod windows are), so its keys do not stand over a cutscene. Its `labels` property (true) leaves out the rows'
  Ctrl and Alt labels, for a touch screen with no keyboard (seen on the iPhone Duo, 2026-12-15: the labels named
  keys it has not got, and the bar had no way to turn the set); their column then holds an arrow on each row, up
  on Ctrl's for the previous set and down on Alt's for the next. An arrow turns the set through `palette_turn`,
  which the held palette's Up and Down keys now call too (the same `Macros::switch` and flip as before).
- `ui.skin.style("corners", "avoid")` is the one style a mod picks (corners.rs; `screen_corner` is 0 on a desktop
  window, so there it changes nothing). Borders, rows and tabs are a theme's.
- The network meter form is the top bar's netstat box at 92 x 36; the location line and the status icons follow its
  drawn rect (`Modern::top_row`).
- The location panel's default anchor is the chat window as upstream's, and the macro bar (flush on the vitals
  strip, flush on the chat window) only while a mod shows either (`PLACES_LOOK` bit 2): with the stack hidden the
  layout editor would draw no join between the location panel and the chat window.
- In the neon style a panel on a round glass (`borders::on_glass`: small top corners, the glass's at the bottom) drew
  its fill, colour wash and sheen with the largest corner's radius at all four corners (`neon::window` took one
  radius), so the chat window's fill had the glass's corners at its top under a correct outline (seen on the iPhone
  Duo, 2026-12-15). They take each corner's own now (`neon::outline_rc`, test `outline_keeps_each_corners_radius`);
  a window with one radius is drawn as before (the 22 pictures unchanged).
- `modern-shot --skin <mod folder>` (repeatable, `--skin-set key=value`) runs a mod's entry file and `load` handlers
  with no game (`lua::skin_alone`).
- Checked by `modern-shot`: the 22 pictures of the workspace's `tools/modern-shots.sh` are byte for byte upstream
  master's; the Mobile Skin at 800 x 1280 (Bronze) and 1280 x 800 (Neon) draws the plates, the top row, the
  vitals strip and the party list where the earlier form put them.
