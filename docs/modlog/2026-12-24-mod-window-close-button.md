## Lua mod windows have a close button (ours, 2026-12-24)
Ours, not retail's: Lua mod windows and their modern panels are ours.
- A titled mod window that takes the keys has the Settings window's cross (`title_close`, `Show::closed` in
  `client/modern/mod.rs`) at the right end of its title row. A click closes it as Escape does (`Window::close` in
  `client/lua/window.rs`): the window closes and loses the focus, the mod's handler gets 'close', and the cancel
  sound plays. A line being typed is ended and kept first, as a click elsewhere ends it.
- None on a HUD window (it never takes the keys, so Escape never closes it), on one standing in for a built-in
  panel (`panel = 'focus'` and the like), on an untitled one, or on the voice chat's windows.
- A titled window's title is cut 32 points before the frame's right end so a long one does not run under the cross;
  this holds for the Settings window too.
- Modern UI only; the classic UI's mod pages are unchanged.
- Tested in `close_button` (`client/lua/window.rs`) and `a_mod_windows_cross` (`client/modern/modwin.rs`). Not yet
  run in game.
