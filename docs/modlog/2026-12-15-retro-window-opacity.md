## Retro themes: a window's background follows Panel Opacity alone (ours, 2026-12-15)
Not the game's look, on purpose. The Retro themes draw a window with the game's window style pieces
(`modern/retail.rs`, the style library FUN_1022a290 draws). The game's styles make most backgrounds partly clear:
the background cell's colour carries an alpha (style 1's is 49 of 128 at its top), and the game draws it so. Under
the modern layer the panels' opacity (Settings' Panel Opacity) multiplied that, so at 100% the world still showed
through a window (seen on the iPhone Duo, 2026-12-15, Retro 1 Blue).
- A window's background piece (0, or 9 for the other background) is drawn from a copy of its image with solid
  texels (`retail::follow`, key suffix `GROUND`) and with no alpha but the panels' opacity (`retail::vertex`,
  `ground`): Panel Opacity alone says how see-through a window is. Test `a_window_background_follows_panel_opacity_alone`.
- The edges, corners, controls (buttons, fields, slots) and the hand keep the game's alpha.
- The game-drawn windows the modern UI still shows (their frames are `skin.rs`'s) are not changed here.
- `modern-shot` has no game art, so its 22 pictures (unchanged) do not draw the Retro chrome; not seen in game yet.
