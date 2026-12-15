## XP Tracker: limit and capacity points are counted from their battle messages (ours, 2026-12-13)

- Retail keeps the limit points, the merit bits and the most merits of s2c 0x063 type 2 at DAT_104869d6 (u16 @8,
  u16 @0xa, u8 @0xc of the packet, copied as two dwords). FUN_10099360 (the 0x063 handler, build 30261204_0) is the
  only code that writes them: the xrefs of 0x104869d6 and 0x104869da are those two stores and one address-of
  (FUN_100992c0). No battle message handler adds a gain to them, so the client's limit points are what the last
  0x063 type 2 held. Type 5 (the job points' block, DAT_104869e0) is written in the same handler.
- Not answerable from the client's code: when a server sends 0x063. PointWatch adds each gain's message to its
  own totals between 0x063 packets, which fits a server that does not send one with every gain. A packet capture
  of a kill with limit points would show it. The XP Tracker mod read `game.stats().limit_points` once a second.
- Ours: the mod (`assets/mods/xp-tracker`, 1.0.3) counts limit points from battle messages 371 / 372 and capacity
  points from 718 / 735 (param1 the points; the ids are the ones Windower's PointWatch counts), and shows the last
  totals the server sent plus those gains: 10000 limit points bank a merit and 30000 capacity points a job point,
  and with the most banked the points stop one short. A 0x063 with other totals replaces ours. Experience is still
  read from `game.stats()` (s2c 0x061).
