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
- `ui.skin.style("corners", "avoid")` is the one style a mod picks (corners.rs; `screen_corner` is 0 on a desktop
  window, so there it changes nothing). Borders, rows and tabs are a theme's.
- The network meter form is the top bar's netstat box at 92 x 36; the location line and the status icons follow its
  drawn rect (`Modern::top_row`).
- The location panel's default anchor is the chat window as upstream's, and the macro bar (flush on the vitals
  strip, flush on the chat window) only while a mod shows either (`PLACES_LOOK` bit 2): with the stack hidden the
  layout editor would draw no join between the location panel and the chat window.
- `modern-shot --skin <mod folder>` (repeatable, `--skin-set key=value`) runs a mod's entry file and `load` handlers
  with no game (`lua::skin_alone`).
- Checked by `modern-shot`: the 22 pictures of the workspace's `tools/modern-shots.sh` are byte for byte upstream
  master's; the Mobile Skin at 800 x 1280 (Bronze) and 1280 x 800 (Neon) draws the plates, the top row, the
  vitals strip and the party list where the earlier form put them.
