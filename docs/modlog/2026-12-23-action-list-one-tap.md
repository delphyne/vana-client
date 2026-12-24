## A tap in the one action panel opens the next window and no more (ours, 2026-12-23)
Ours, not retail's: on a narrow screen the action menu, its categories and the list share one panel (`action_panel`).
- The list was drawn in the frame of the tap that opened it, under the ids of the panel just tapped, so its row at the
  same place in the order took the tap too: Job Traits tapped answered "Job traits are always active." (its first row).
- A window waits for the next frame when the shared panel has been drawn in this one (`standing` in
  `client/modern/lists.rs`). Seen in game in an iOS Simulator build of the fork with the same change.
