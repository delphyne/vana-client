## ui.skin.sprite: game sprites, tint and slice (ours, 2026-12-15)
Nothing of retail's is claimed: the game has no mods. The art is the game's, read from the player's files.
- `ui.skin.sprite(name, {game, index})` replaces a modern UI sprite with a game sprite: the one `hud.image` draws,
  baked by `GameUi::hud_sprite` in the current window style (MODLOG "hud.image: game sprites"), then flattened into
  one picture by `BakedSprite::flatten`. The pack's sprites are single pictures (`Art::set_skin` takes pixels), so
  the cells cannot be drawn one by one there as `hud.image` draws them.
- `flatten`: each cell, in order, covers the parallelogram its first three corners span (a pixel centre's place
  along the two edges, 0 .. 1), sampled nearest from its baked texels at the uv there; an over cell (and blend off,
  baked to alpha 1 where its alpha test passes) by plain alpha; a subtracted cell as `darken_rgba`'s black overlay, as
  the modern `hud.image` draws it; an added cell adds its colour times its alpha, its brightest channel taken as its
  cover where nothing is under it, since a flat picture has no screen under it to add to. Tested on upright and
  turned cells, a subtracted one over an opaque one and an added one alone (`flatten_places_and_blends_cells`).
- `UiFile::sprite_rgba` is not used: it reads each cell as the upright rectangle between its first and last corner,
  blends every cell as alpha and reads the menus' copy of the window style library, the first style's (the second
  review of `hud.image`'s game sprites).
- Checked against the installed game (`gauge_sprites_flatten`, skipped without it): windowps 38, the bar trough,
  flattens to 72 x 8: two blend-off caps 4 wide, opaque where shown, round a middle at the cell's alpha, 49 of 128
  (98 of 255), light cyan; windowps 97, the fill, to 64 x 6, red (its cell colour 97, 33, 33).
- `tint = {r, g, b}` (each 0 .. 4) multiplies a game sprite's colours and rounds: the game draws one bar sprite in
  several colours by its draw tint.
- `slice = {left, top, right, bottom}` (logical pixels, 0 or more) gives the sprite its own nine-slice insets in
  place of the pack's (`Art::set_skin`'s `slices`), with a game or a PNG source; the trough's caps need it. A later
  call without `slice` drops the mod's.
- A texture whose key starts with `lua::GAME_KEY` is drawn with NEAREST filtering; every other skin texture stays
  LINEAR. The key carries the library, index, window style and tint.
- Mod phase only, as `hud.image`'s `game` (`api::gu`): in the lobby it raises. The errors (both sources, `index`
  without `game`, a bad `index`, `tint` or `slice`, a game sprite with no game UI) are tested in
  `native_panels_and_skin`; slices in `skin_replaces_and_gives_back`.
- Checked by `modern-shot`: the 22 pictures of `tools/modern-shots.sh` in the workspace are byte for byte the
  `mod-hud-image-game` tip's.
