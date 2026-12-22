## Gearshift's Swap Messages (ours, 2026-12-21)

- Gearshift 0.2.21 has a setting, Swap Messages (`swap_lines`, off by default): a chat line for a swap it sends, with
  why and the piece for each slot (docs/mods/gearshift.md). `core.packets` takes the reason from its caller and
  `core.tell` says it; with the setting off nothing is looked up. What is sent, and when, is unchanged.
- The same line again within 10 seconds is left out: a file that asks for a piece the server refuses sends it again
  every few ticks. A file's own swap output (showswaps, debug, showgearswaps) takes the line's place, and the line takes
  the Weapon Skill Line's when a piece changes.
- Checked by the mod's tests with a made-up game (`gearshift/tests/swap_messages.lua` for the four kinds of file,
  `builder_sets.lua` for the set builder).
