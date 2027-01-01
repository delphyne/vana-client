## Select screen: the face comes from the look table (2026-12-31)
<!-- dll-build: 30261102_0 -->

- The 0x20 record's make block (record +0x2C) holds the face three times: the face number u16 +4 (0..7), the hair u8 +8
  (0 / 1), and the look table's first u16 +12 = race << 8 | face number * 2 | hair.
- The select scene (FUN_102442e0; 2019 build FUN_10238580) copies the eight u16 at +12 (getter FUN_100db770) and keeps the
  low byte of the first as the face model. It reads neither +4 nor +8 for the model.
- Ours took +4, so every character showed the model numbered by its face alone: a Hume M 3B (5) as 2A (2), an Elvaan M
  6B (11) as 3B (5). Both match the screenshots in issue #475. LSB writes the face model into all three
  (data_session.cpp), so its characters looked right.
- The creator fills the block for 0x21 the same way (FUN_100e3e70; 2019 build FUN_100e1240, from FUN_10233700): +0 race,
  +2 job, +4 face number, +6 nation, +8 hair, +9 size, +12 the table (the face entry, 0x1000, 0x2008, 0x3008, 0x4008,
  0x5008, 0x6000, 0x7000), +0x1D 1. Ours had sent only the table's face byte; the face number, the hair, the race's
  byte, the gear and the level were 0. LSB reads only the race, job, nation, size and that face byte
  (login_helpers.cpp). Not tried live.
