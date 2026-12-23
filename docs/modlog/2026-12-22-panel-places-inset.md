## Panels are placed from the content's corner (ours, 2026-12-22)
Nothing of retail's: the modern interface's layout is ours.
- A panel's place is a share of the screen's content, but was measured from the glass's corner. With a strip kept clear at
  the left (a phone's camera) one placed from the right stood that far short of the right edge, over the chat window.
  `Panels::resolve_sized` and what saves a place (`show`'s drag and resize, `edit.rs`) now go by the content's top left.
  With nothing kept clear, as on a computer, the places are the same. Tested in `places_start_at_the_contents_corner`.
  The edge windows (`extras.rs`) save and draw by their own measure, held inside the content, and are left as they were.
