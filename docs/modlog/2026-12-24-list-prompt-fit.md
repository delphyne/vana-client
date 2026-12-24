## What stands under a list stays on the screen (ours, 2026-12-24)
Ours, not retail's: the modern windows' sizes.
- A list of a fixed height pushed what stands under it off a short screen: the shop's Sell count with OK and Cancel,
  the Journal's description. `kit::over_foot` gives the list the height left over what stood under it the frame before
  (`kit::foot` measures it), three rows at the least; the cursor's row stays in view as the height changes.
- Used by the shop, auction house, crafting, delivery picker, Journal, Blue Magic, automaton, maze, merits, job points,
  Alter Ego Points, celestites and the blacklist. The macro books, equipment sets, area, people and linkshell lists are
  only kept to the screen's height.
- Test `what_is_asked_under_a_list_is_on_screen`. Seen in iOS Simulator builds of the fork with the same change: the
  shop's Sell, and the Journal's Records of Eminence and Key Items. On a screen about 340 points high the auction
  house's price buttons and part of the Journal's description were still cut.
