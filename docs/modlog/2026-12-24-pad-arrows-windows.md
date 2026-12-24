## A controller's d-pad reaches the windows that take the arrow keys (ours, 2026-12-24)
Ours, not retail's: which of our windows have the keys.
- The d-pad gives a window arrow keys only while `InputState::window_active` or a target prompt says one is up. Some
  windows that take the arrows were not counted there, so in them confirm and cancel worked and the d-pad did not: the
  Mog House's gardening menus and layout mode, the linkshell list, currencies, Unity, the automaton's equipment and
  sets, merits, job points, Alter Ego Points, celestites, Blue Magic sets, the maze and the concierge.
- `window_keys` in `client/mod.rs` names them, for the controller alone.
