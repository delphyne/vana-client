## A skin places the vitals strip and the macro bar (ours, 2026-12-22)
Nothing of retail's: the modern interface and its skin API are ours.
- `ui.skin.place` takes `vitals` and `macro bar`, which it only took as something to stand on before. The bar stands on
  the strip and the strip on the chat window (`default_place`); a skin that stands the strip on the bar has the bar on
  the chat window without placing it, so neither is held to the other in a ring (`place_with`, test
  `a_skin_turns_the_chat_stack_round`). The location panel and the action menu, which ride the stack, go on whichever
  of the two is the upper one. A hidden bar takes no room, so the strip is then on the chat window.
- An anchor may name `network`, the box at the top right (`netstat`), which no skin places. Tested in
  `native_panels_and_skin`.
- Seen in the iPhone Duo Simulator with the Mobile Skin, the macro bar up and hidden.
