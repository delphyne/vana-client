## The modern battle menu folds, and its suggestions stand in columns (ours, 2026-12-22)
Nothing of retail's: the commands, their order and what each does are as before; a skin asks for the rest
(`ui.skin.panel("combat", ...)`), and with none the menu is as it was.
- `rows`: how many rows of commands show. When there are more, the last cell reads More and opens the rest as a block
  under the first cells, which keep their places; Less folds them. The cursor moving onto a folded command opens them.
  The keys and the drawing share `menu_fold` and `fold_step` (test `fold_step_keeps_the_first_cells`).
- `suggestion_columns`: a mod's rows side by side, read across. Left and Right go to the one beside, before a family
  row's Right opens its spells; Up and Down go to the line over or under (`suggest::across`, `suggest::along`, test
  `the_cursor_walks_the_columns`).
- `columns` spreads the commands evenly, so four columns are all used by six commands (they stood 2, 2, 2 and none);
  the keys follow (`column_span`, test `column_step_moves_across`).
- `slim`: no heading over the suggestions, a few points over and under the rows, and commands at the least pressed height.
- `width` goes up to 4000 (it was 600), for a menu across a wide screen; the menu is never wider than the screen. A family's spells open under their row where the panel leaves no room at its
  right.
- Seen in the iPhone Duo Simulator, by keys and by taps, with rows from a test mod.
