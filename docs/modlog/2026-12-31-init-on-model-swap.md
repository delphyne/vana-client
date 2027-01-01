## A drawn model swapped for another base file runs its `init` (2026-12-31)
<!-- dll-build: 30261102_0 -->

- Every look change frees the model (FUN_10095dd0 -> FUN_10092900), and FUN_1008f740 makes the next one with +0x128 &=
  0x5fffffff: bits 29 and 31 clear, so FUN_1008c480 plays the new model's `init`.
- Ours keeps a drawn model until the next is on the GPU (MODLOG "A changed look without the blink") and kept its `init`
  state too, for any look. That is right for a gear swap on one race, not for another model id: a luopan sent as file
  53151 and then as 53147 never ran 53147's `init`, so its `eff0` and `mh00` never started (issue #466).
- Now a swap to a model with another first file (an NPC's model id, a race, a player's costume or species) clears the
  `init` flag and starts the weapon hides over from the new model's (`Actor::adopt`). The old model's tasks and
  generators had already gone at the swap (`Effects::model_generators`). A swap on the same base file keeps both, as
  before.
- Live (2026-12-31, a local server, an NPC sent as model 2856 and then 2852): before, only 53147's model generators
  started; now its `eff0` and `mh00` run about 1.2 and 2 s after the swap and the ball and bubble show.
