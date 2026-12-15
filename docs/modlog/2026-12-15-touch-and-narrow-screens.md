## Touch sizes and narrow screens (ours, 2026-12-15)
Nothing of retail's is claimed: the modern interface is ours. Written first 2026-12-07 with a Touch Targets
setting; here as it stands without one.
- `[sizes] rows` (0.6 .. 2) and `target` (0 .. 64 points) are theme sizes a mod sets over the theme's
  (`ui.skin.metric`). `Theme::row(h)` = `max(h * rows, min(target, 2h))`, `Theme::control(h)` = `max(h, target)`;
  with neither set both are `h` (`rows_and_target_size_rows`).
- `Theme::touch` is what pressed last, a touch or a mouse button (`Modern::ui`, egui's `any_touches` /
  `pointer.any_pressed`), kept over a theme switch (`Theme::carry_skin`). It decides what a finger does (a drag
  scrolls a list and the full log, a tap on a status icon shows its card), not the sizes.
- Under 700 points across (`modern::narrow`): Settings and Mods show one column at a time; the main menu opens its
  categories in its own panel; the chat window takes the whole width. Any width: a window wider than the screen is
  held to it and its contents slide sideways; a resizable panel is never wider than the screen; Status and Journal
  squeeze their two columns (`modern::squeeze`, by the theme's margin); the main menu gives way to the window it
  opened when both do not fit.
- Controller badges (`Modern::set_pad`, set from `gamepad.connected()`): the confirm button's on the cursor's
  control, the d-pad's on a setting, the cancel button's on the narrow windows' back buttons.
- The zoom is the window's shorter side against 1080 (`Theme::zoom([w, h], scale)`): unchanged for a window wider
  than tall (`zoom_goes_by_the_shorter_side`).
- Checked by `modern-shot`: the 22 pictures of the workspace's `tools/modern-shots.sh` are byte for byte upstream
  master's; `--touch --pad` at 800 x 1280 drawn and looked at.
- Not sized by `rows` and `target`: the HUD panels, and rows with no height constant of their own.
