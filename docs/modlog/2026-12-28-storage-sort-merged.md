## Auto-sort over a merged bag's parts (ours, 2026-12-28)

The modern storage view shows numbered bags as one list (Mog Wardrobe 1 to 8, Mog Safe and Safe 2), but its Auto-sort
sorted each container alone and the list showed them one after another, so it started again at each part. With
Auto-sort on for all of the bag's parts, its rows are now in the same order (`auto_sort_c`'s, by Sort Type) over the
whole list. Only the list's order changes: every item stays in its container and slot, and the sort packets (c2s 0x03A,
one per container) are as before. Turning Manual Sort on lists the parts one after another again, since it works within
one part. Retail has no merged list; this is not its behaviour.
