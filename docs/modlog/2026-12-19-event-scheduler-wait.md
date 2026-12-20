## Event op 0x55 waits for the scheduler's effect task (2026-12-19)

- Op 0x45 (FUN_100b44c0 -> FUN_100b4390 -> FUN_10062e20 -> FUN_10056c70, 30261204_0) makes the scheduler's task in
  the effect task list at once when FUN_10072290 finds the scheduler, after FUN_100731b0 asks for the file. Not
  read: whether FUN_100731b0 loads the file before it returns. If it does not, a start with the file not in makes
  no task in the retail client; ours queues the start until the file is in, then runs it.
- Op 0x55 (FUN_100b4950 -> FUN_100b4af0 -> FUN_10062ed0) reports busy while the scheduler's file is not loaded, or
  while FUN_10057010 finds a task of that scheduler on the (actor, target) pair. So the wait lasts until the task's
  ops have run, including a scheduler with no waits of its own.
- Op 0x52 (FUN_100b48d0 -> FUN_100b49d0 -> FUN_10062e80) stops the task.
- Ours: an event scheduler has two halves, the camera runner's copy and the effects task, which starts at the next
  effects tick. The wait used to ask only the runner's copy, which ends at once for a scheduler with no waits.
  The op 0x52 after the wait then dropped the effects task before its ops ran. In zone 230 event 0x3a7 (DAT 57080),
  `sa15` turns the screen blur on (screen op 0x0e) and `0000`'s op 0x0e with alpha 0 turns it off. The off op was
  dropped, so the blur stayed on over the whole world after the scene. The wait now counts both halves.
- The task's speed (FUN_10056ce0 -> FUN_10057270 -> FUN_100573e0, +0x9c) comes from op 0x45's last operand: 0
  gives 1.0, 1 sets the loop flag +0x141 with speed 1.0, and n > 1 gives n / the scheduler's length (resource
  +0x7c). Our effects task now takes the camera runner's speed for n > 1, so a wait on a sped-up scheduler ends
  with the runner's copy. Six schedulers that events wait on are started that way, e.g. DAT 30866's `s083` (120
  ticks, n = 60). The loop flag is not carried to the effects task: no event in the sweep waits on a scheduler
  started with 1.
- Besides screen op 0x0e, the retail client turns the blur off in the area unload FUN_1018cbf0. Its callers are
  the zone and area load FUN_1018cad0, event ops 0x34 / 0x35 (FUN_100b5a90), FUN_1018c910 and FUN_102471e0.
- Checked by tests that load DAT 57080 and run `0000` to its end, and run DAT 30866's `s083` at speeds 1 and 0.5.
  Checked across the game data with a one-off audit: an event sweep of every zone listed the 5418 schedulers that
  ops 0x55, 0xa0, 0xa2, 0xbc, 0xc6, 0xce, 0xd1 and 0xd6 wait on. Each was run in the effects engine with no actors:
  5402 ended 3 to 5 ticks after the runner's length, and the other 16 are not in their files (the entry is dropped
  after 1 tick). Not covered: ops that wait on a real actor, which the audit ran without. Seen in game: zone 230
  event 0x3a7 on a local LandSandBoat server, where the screen goes hazy at Lilisette's "Oh..." and is clear again
  by Amaura's next line.
