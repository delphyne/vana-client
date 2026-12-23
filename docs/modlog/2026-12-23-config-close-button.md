## The modern Settings window has a close button (ours, 2026-12-23)
Ours, not retail's: the modern Settings window and its title row are ours.
- A cross at the right end of the title row (`title_close` in `client/modern/mod.rs`) closes the window from any page,
  search or prompt. Escape goes back a step at a time, and is another window's or the chat line's while one of those has
  the keys.
- It leaves by the same way as Escape on the page list (`close` in `client/modern/config.rs`): what was changed is kept
  and saved.
- The cross stands in the frame's top right corner, by last frame's width before a mod's scale (`Modern::sizes`); where
  the frame runs past the screen's right edge it stands at that edge, or where egui cuts the contents of a scaled panel.
- Limit: only its place across the screen is kept. A mod's scale above 1 about a lower or middle origin can take the
  title row, the cross with it, over the screen's top.
- Clicked in game from a search on a topic page, in an iOS Simulator build of the fork with the same change.
- `Show::closed` gives any titled panel the button. Tested in `the_title_rows_cross_closes`.
