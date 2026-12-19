## Event op 0x55 waits for the scheduler's effect task (2026-12-19)

- Op 0x45 (FUN_100b44c0 -> FUN_100b4390 -> FUN_10062e20 -> FUN_10056c70, 30261204_0) makes the scheduler's task in
  the effect task list at once.
- Op 0x55 (FUN_100b4950 -> FUN_100b4af0 -> FUN_10062ed0) reports busy while the scheduler's file is not loaded, or
  while FUN_10057010 finds a task of that scheduler on the (actor, target) pair. So the wait lasts until the task's
  ops have run, including a scheduler with no waits of its own.
- Op 0x52 (FUN_100b48d0 -> FUN_100b49d0 -> FUN_10062e80) stops the task.
- Ours: an event scheduler has two halves, the camera runner's copy and the effects task, which starts at the next
  effects tick. The wait used to ask only the runner's copy, which ends at once for a scheduler with no waits.
  The op 0x52 after the wait then dropped the effects task before its ops ran. In zone 230 event 0x3a7 (DAT 57080),
  `sa15` turns the screen blur on (screen op 0x0e) and `0000`'s op 0x0e with alpha 0 turns it off. The off op was
  dropped, so the blur stayed on over the whole world after the scene. The wait now counts both halves.
- Besides screen op 0x0e, the retail client turns the blur off in the area unload FUN_1018cbf0. Its callers are
  the zone and area load FUN_1018cad0, event ops 0x34 / 0x35 (FUN_100b5a90), FUN_1018c910 and FUN_102471e0.
- Checked by a test that loads DAT 57080 and runs `0000` to its end. Not seen in game yet. Open: the other ops of
  the 0x55 family (0xa0, 0xa2, 0xbc, 0xc6, 0xce, 0xd1, 0xd6) were not checked against this.
