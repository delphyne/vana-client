## The modern battle menu folds, and its suggestions stand in columns (ours, 2026-12-22)
Nothing of retail's: the commands, their order and what each does are as before; a skin asks for the rest
(`ui.skin.panel("combat", ...)`), and with none the menu is as it was.
- `rows`: how many rows of commands show. When there are more, the last cell reads More and opens the rest as a block
  under the first cells, which keep their places; Less folds them. The cursor stops on More and Less, and Enter presses them.
- The arrow keys go by the cells on the screen (`modern/menugrid.rs`, tests there), in the suggestions and the commands
  alike: Up and Down to the line over or under, wrapping between the last and the first; Left and Right to the cell
  beside, and past a line's end to the next line or the one before. With several columns, Right no longer opens Magic's
  categories, swaps Disengage or opens a family's spells: the row's arrow, clicked or tapped, does the first two, Enter
  the last. With everything in one column the keys are as before.
- `suggestion_columns`: a mod's rows side by side, read across.
- `columns` spreads the commands evenly, so four columns are all used by six commands (they stood 2, 2, 2 and none;
  `column_span`).
- `slim`: no heading over the suggestions, a few points over and under the rows, and commands at the least pressed height.
- `width` goes up to 4000 (it was 600), for a menu across a wide screen; the menu is never wider than the screen. A family's spells open under their row where the panel leaves no room at its
  right.
- Seen in the iPhone Duo Simulator, by keys and by taps, with rows from a test mod.
