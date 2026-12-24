## The action lists fit a short screen (ours, 2026-12-23)
Ours, not retail's: the modern spell and ability lists showed retail's twelve rows (`magic::VISIBLE`) whatever the
screen's height. With a skin's taller rows on a phone held sideways the title was over the top of the screen.
- A list shows the rows there is height for, three to twelve (`fitting` in `client/modern/lists.rs`), and its scrolling
  goes by that number (`magic::rows_shown`). The classic list sets it back to twelve.
- On a screen too short for a full list the action menu, its categories and the list are one panel, as on a narrow one
  (`one_action_panel`), drawn over the chat window.
- Limit: the category window does not scroll, so its last rows can be under the bottom of a very short screen.
- Seen in game in an iOS Simulator build of the fork with the same change: Job Traits on a phone held sideways, with a
  list of three rows scrolled by the keys.
