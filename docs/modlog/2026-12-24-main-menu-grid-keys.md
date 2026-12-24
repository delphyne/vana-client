## In columns the main menu's arrow keys only move (ours, 2026-12-24)
Ours, not retail's: a skin's columns (`ui.skin.panel("command", {columns = n})`). With one column the keys are as before.
- The keys go by the cells on the screen, as the battle menu's do (`modern/menugrid.rs`): Up and Down to the line over or
  under, Left and Right to the cell beside and past a line's end to the next line or the one before. They walked down
  the columns, and Right in the last column opened a category; now Enter or a click opens it.
- On a narrow screen a category has the menu's place under a row that goes back: that row is a cell too, and Enter on
  it goes back, as Escape does. Test `a_row_over_the_columns`.
