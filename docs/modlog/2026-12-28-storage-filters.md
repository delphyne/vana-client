## A filter in the storage window (ours, 2026-12-28)

The modern storage view has a line of filter buttons under its tabs: Job (the item's job bits), Slot (its equipment slot
bits; both ears are one, both rings are one) and a level button (the item's level at or under ours in the chosen job, or
in the main job when none is chosen). Each narrows both panes and the type-to-search hits, and hides what is not gear.
The titles then say how many rows show beside the bag's own count. Race, superior level and encumbrance are not looked
at, so a row let through may still not be wearable now.

The rows are filtered where they are made (`rows`, `shown_inventory`), so the cursor, moves, the item details and
`ui.native.list` count by what shows. Auto-sort works as before on the whole bag; Manual Sort is off while a filter is
on. The filter stays when the tab changes and is gone when the window closes. Num+ goes to the sort buttons, then the
filter line, then back to the list. Retail has no such filter.
