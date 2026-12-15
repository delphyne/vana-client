## Theme style: radius in every drawn style (ours, 2026-12-15)
Nothing of retail's is claimed: the modern interface's frames are ours.
- `[style] radius` reached only the neon style: `borders::window` drew the other line-drawn styles (hairline, gilt,
  corners, shadow) at 6 whatever the theme said, and `borders::edge` left an edge window's free corners at the 16
  (open) and 7 (folded) `extras::edge_frame_shape` gives. Both now take the theme's radius in every drawn style but
  `retail`, whose corners are the game's pieces (unchanged, 6 and the edge window's own).
- An edge window's drag outline and a folded one's hover ring take the same radius (`borders::edge_radius`), not
  16 and 7 written in.
- An edge window's least height is 44 (`extras::MIN_H`, was 90), and one pulled up to it is as tall as its
  contents again (`place.h` 0): a window shorter than 90 grew to 90 the first time its width was changed, and only
  the grip's double click gave its height back.
- Checked by `modern-shot`: 21 of the workspace's 22 pictures are byte for byte upstream master's (Bronze's radius
  is 6, and no built-in theme draws a line-drawn style); in the 22nd, Bronze with `--borders hairline`, only the
  Timers' edge windows' corners change, from 16 to 6, as the windows beside them.
