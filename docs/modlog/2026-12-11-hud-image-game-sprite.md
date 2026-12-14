## hud.image: game sprites (ours, 2026-12-11)
Nothing of retail's is claimed: the game has no mods.
- `hud.image` (and `hud.set` on an image) takes a game sprite in place of a PNG: `game` (a sprite library of the
  in-game menus by name, e.g. "menu    keytops3") with `index` (`hud::load_game`, `hud::Picture::Game`). It is read
  from the menu file the client has loaded from the player's game files, so a mod can draw the game's own art (the
  map's point markers, say) without carrying a copy.
- The sprite is drawn from its cells each frame, fitted to the element's rect by the cells' bounds
  (`UiBatch::push_sprite_fit`, `GameUi::game_sprite`), through `cell_quad` as the game's windows are: a cell's four
  corners (keytops3 516, the home point marker, is one cell turned on its corner) and its own blend (additive
  glows, subtractive caption shadows). The first version copied the sprite into a texture with
  `UiFile::sprite_rgba`, which reads a cell as the upright rectangle between its first and last corner and blends
  every cell as alpha: 516 came out as a strip 16 x 2. `sprite_rgba` is as it was (the modern layer's list icons
  and the texture pack tool use it); what it does with turned cells there was not looked at.
- The library is the window style in use when the name is the style library's (`game_ui::mod_lib`: `data.style`,
  which `GameUi::set_style` swaps), else the menus' by name. The menus' own copy of that library is the first
  style's, and the styles differ in their cells (`mod_sprite_library_is_the_style_in_use`).
- The modern UI paints mods' HUD elements with egui (modern/hudmods.rs), which cannot draw cells, and the game
  UI's batch is drawn under that layer, so a sprite drawn there would lie under the mod's own rects and maps. It
  gets a texture instead: `render::ui::sprite_premultiplied` draws the cells on the CPU as `cell_quad` and the
  shader do (two triangles, the sampler's reading between texels, corner colours, the clamp and alpha test, the
  cell's blend) into premultiplied RGBA, which holds "add this, keep that share of the frame" per pixel, so alpha,
  additive, opaque and replacing cells come out as the batch draws them. A subtractive cell is exact over the
  sprite's own cells; over the frame behind the image a texture cannot hold it, and it darkens by its strongest
  channel. The texture is made at the size drawn (1 to 8 pixels a sprite unit) and keyed by library, index, window
  style and that scale.
- The name is taken with or without the trailing blanks the game's files pad it with to 16 bytes
  ("menu    frames  "), and in either case: `UiFile::lib` trims and lowercases it as `UiFile::menu` does, and the
  stored names are kept that way (`norm_name`; `lib_name_padded_to_16_bytes_is_found`).
- It needs the game's UI data, which mods have from load on but only in the mod phase (`api::GuRef`, lent in
  `lua::frame`, binds' functions included: `input::run_binds` runs inside it): in a filter, a packet hook, an
  input filter or a `when_done` callback it raises, as `res.status_info` and `game.map` do.
- `index` without `game` raises ("index needs game"), in `hud.image` and in `hud.set` on any element: `hud.set` with
  `index` alone would otherwise change nothing and say nothing. `game` without `index` raises too.
- Tests: the errors (`hud_image_names_its_picture_one_way`); the fit and the blends on made-up cells
  (`sprite_fit_keeps_corners_and_blends`, `premultiplied_sprite_fills_a_turned_cell`,
  `premultiplied_sprite_keeps_each_blend`); keytops3 516 from the installed game
  (`home_point_marker_is_drawn_whole`, skipped without the game's files, so not in CI).
- Looked at (2026-12-14): keytops3 516, 517, 522, 523, 525, 77, 150, 518 and 519 from the installed game, drawn
  offscreen both ways (the batch through the GPU, the texture over the same backdrop); the two pictures agree and
  show the markers and captioned buttons whole. Not seen in a running client: no mod has drawn one in game yet,
  in either interface.
