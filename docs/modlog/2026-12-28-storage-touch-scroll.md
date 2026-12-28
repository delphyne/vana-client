## A finger's drag scrolls the storage window's panes (ours, 2026-12-28)

Each row of the modern storage window's two panes sensed a drag, to carry its stack to the other pane, so a finger's
drag over the rows never reached the scroll area and the panes scrolled only by their scroll bars. While a finger
points, the rows take taps only (`kit::carry_sense`, which the equipment list uses too): a drag scrolls the pane, a tap
moves the stack across, and the window's help line says so. A mouse's drag carries a row as before. Checked by a test
of a scroll area with such rows (`a_finger_scrolls_rows_a_mouse_carries`).
