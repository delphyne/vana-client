## The item details past a merged bag's first part (ours, 2026-12-28)

The modern storage view's cursor counts rows over all the parts of a merged bag (Mog Wardrobe 1 to 8, Mog Safe and Safe
2), but `items::info_source` and `items::native_list` looked that row up in the one container the view opened on. Past
its last item the details window closed, and in a view opened on a later part they showed another item. Both now read
the rows the view lists, each with its own container, so the item's augments are its own too, and `ui.native.list` and
`ui.native.highlighted` give mods the whole list. The classic view shows one container and is unchanged.
