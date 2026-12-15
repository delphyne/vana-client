## Theme style: tabs, raised or underline (ours, 2026-12-15)
Nothing of retail's is claimed: the modern interface's tabs are ours.
- `[style] tabs` picks how `tabs::paint` draws a tab: `raised` (the default and every built-in theme's: a box with
  rounded top corners, the open one taller and opening into what is below, or the neon face where the theme's
  controls are neon) or `underline` (no box in any controls style: the label centred in the row, a 2-point gold
  rule on the baseline under the open tab, a 1-point bronze one under the pointer's, the keyboard cursor as a
  focus outline). The baseline under the row is drawn as before in both.
- Read as the other style keys are: inherited from the base, a bad name left out and said with the base's standing
  (`tabs_style_from_the_theme`).
- Checked by `modern-shot`: the 22 pictures of `tools/modern-shots.sh` in the workspace are byte for byte upstream
  master's; a disk theme with `tabs = "underline"` draws the chat window's tabs as labels over a gold rule.
