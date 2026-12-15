## Theme sizes: pad, and ui.skin.metric over the theme (ours, 2026-12-15)
Nothing of retail's is claimed: themes and the mod API are the modern interface's.
- A theme's `[sizes]` takes `pad`, the room between a window's frame and its contents as a share of the standard
  room (0 .. 3, 1 the standard), beside `ui`, `title` and `small` (6 .. 64). Each key's range is in `theme::SIZES`;
  an unknown key keeps 6 .. 64. A value out of range is left out and said, the base's standing
  (`sizes_from_the_theme_then_the_mods`).
- The standard room was two constants in `modern/mod.rs` (`MARGIN` 22 / 16 / 18, `ROOM_MARGIN` with a bottom of
  26). They are `Theme::margin` and `Theme::room_margin` now, scaled by `pad` and rounded, and every reader of the
  two takes them from the theme: `Panels::show` (free and held windows), `extras.rs`'s fixed-height edge window,
  `topbar::boxed` and the chat window's chrome.
- `ui.skin.metric(name, value)` sets `ui`, `title`, `small` or `pad` over the picked theme's while the mod is
  loaded, as `ui.skin.colour` sets its palette: the newest mod's value in use, `false` or an unload giving back the
  one before, the theme's with none (`Theme::set_metrics`). A theme switch keeps the mods' sizes
  (`Theme::carry_skin`). The names are the theme's keys.
- egui's own text styles (tooltips, unsized labels) follow `small`: Body and Button at `small`, Small at
  `small - 2`, Monospace at `small - 0.5`. They were the constants 14.5, 14.5, 12.5 and 14.0, which is what every
  built-in theme's `small` of 14.5 gives.
- Checked by `modern-shot`: 22 pictures (Bronze, Neon, Retro 1 and Retro 5 with the kit and the menus; the
  settings, editor, modes, mods, GM, controller and favourites windows; 1280 x 800 at 40%, 3840 x 2160 at 100%; the
  hairline styles) are byte for byte upstream master's, the set the same over two runs; a disk theme with `ui` 13,
  `small` 12 and `pad` 0.5 draws smaller text and tighter frames.
- Row heights and the least height of something pressed are not theme sizes yet: open.
