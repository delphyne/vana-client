## A finger's tap reaches the rows of the wheel-scrolled lists (ours, 2026-12-22)
Nothing of retail's: the modern interface's touch input is ours.
- The magic, trust, ability, mount, item and equipment lists took no taps while a finger points: `kit::drag_wheel` laid an
  area that only senses drags over the rows after them, and egui 0.37 gives no click to a widget under one of those
  (`hit_test.rs` `hit_test_on_close`). The area is now laid before the rows, where they were the frame before
  (`kit::drag_area`). Tested in `a_tap_reaches_a_row_and_a_drag_scrolls`.
- A finger's drag over the equipment list scrolls it; carrying a piece to a slot by dragging stays a mouse's.
