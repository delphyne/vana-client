## Windows taller or wider than the screen (ours, 2026-12-24)
Ours, not retail's: the modern windows' sizes and places.
- `Panels::show`: a panel whose contents were taller than the screen the frame before scrolls under its title row, and
  the view follows a cursor that moved. A panel put at a point is brought back on the screen by its last size, and
  slides sideways when it is wider than the screen. Not for the chat window, panels of a fixed height, or windows held
  to an edge (these have a scroll of their own).
- `kit::room` is the height left for what is drawn next in a panel and `kit::share` a part of the screen's within it, so
  the pages of Settings, Mods, Storage, Help and UI Modes take the room there is instead of a set part of the screen.
- The item info is narrower beside a window that leaves less than its 420 points, and goes under one that leaves no
  room beside it. A prompt (Yes / No, an event's
  choices, the Mog House door, K.O. and raise) is in a layer over every window: raised among them it could stay under
  the window it came from (test `a_prompt_is_over_the_windows`).
- The menus opened over a row have the theme's row height, and scroll when taller than the screen. The first-run page
  and the chat settings scroll too, and the title's help strip is behind its Config window.
- Test `a_panel_too_tall_scrolls`. Seen in iOS Simulator builds of the fork with the same change, on a screen about
  340 points high and on one 402 points wide.
