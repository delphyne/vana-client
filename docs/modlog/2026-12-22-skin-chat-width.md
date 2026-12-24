## A skin sizes the chat window and locks panels (ours, 2026-12-22)
Nothing of retail's: the modern interface and its skin API are ours.
- `ui.skin.panel("chat", {width = ...})` gives the chat window's width in points in place of the client's own
  (`chat.rs` `default_room`), cut to the screen's; under 0 it is that much less than the content's width. A width the player has dragged is kept over it, as over the client's
  own (`Panels::room`). The vitals strip takes the chat window's width as before. Tested in `chat_width_by_skin`.
- `modern-shot --skin` tells the mod the picture's size (`hud.screen`), so a skin that goes by the screen's shape is
  drawn as it would be on it.
- The macro bar's keys fit the chat window's width where a skin gives it one (`macros.rs` `palette_key`), so the bar does
  not cover the panel beside it.
- `chat`'s `lines` is its height the same way, in lines of the chat's own font.
- `locked`, on the panels of `hud.rs` `LOCKS`: `Panels::place` gives a locked panel its default place and leaves the
  saved one unused, and its area takes no drag and has no size grip. `Panels::locked` is also true of a panel held to a
  locked one, whose drag moves the whole group. Tested in `locks_by_skin` and `a_locked_panel_stays`.
- With `corners` `avoid`, the chat and party windows on the screen's bottom edge stay on it (`Panels::corner_shift`), and a
  frame there follows the glass's corner on each side it reaches (`corners::on_glass`), not only when it is as wide as the
  screen. A target held to a party list that is not drawn goes down onto the edge there. The chat's lines move with the window where that is moved out of a corner.
- `target`'s `width` goes down to 120; a plate under 240 is drawn as a slim party row is (`narrow_target`), with room for a cast's
  bar and name under the HP bar.
