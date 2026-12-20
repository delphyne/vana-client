## A mod's packet injected before the zone-in waits for it (ours, 2026-12-20)

- Seen in game (the user, 2026-12-20; read in the client's log): twice a warp from a home point or survival guide
  ended at the character screen. Each time a mod (the map mod's Map Point Requests, 1 s after an event with such a
  point ends) injected c2s 0x114 as the warp's zone change came: the client sent it in a datagram of its own 43 ms and
  169 ms after the new session's login (0x00A), before the server's answer. The server answered the login twice ("a
  repeated zone-in ignored"), and its reply to our first datagram after the zone-in was 0x00B state 1, a logout. A
  third time the 0x114 went 42 ms after the login and the server answered once, and the zone-in held; so the early
  packet is the difference seen, not a cause traced in the server.
- Ours: `client/net.rs` `Session::commands` sent a mod's own batch (`NetCommand::SendBatch` with session 0, from
  `packets.inject_out`) at once, while the timer's datagrams (`send_due`) wait for the zone-in. Such a batch is now
  held in `Session::early` until the session's first timer datagram after the zone-in has gone and is back from the
  hooks, then sent in a datagram of its own, so the zone-in's 0x00C / 0x011 go first. After that an injected batch
  goes at once, as before. A batch held when the session ends (another zone change, a logout) is not sent.
- Retail (30261204_0) holds nothing back: its connect FUN_100fa000 clears the whole session, the send queue included,
  FUN_100fab40 builds every datagram, the login's in connection states 1 and 2 too, from what is queued
  (FUN_100fdd40), and the send gate FUN_100fc510 does not look at the state. So a packet its game queued before the
  zone-in would go with the login; which of its senders can run in that window was not read. Holding a mod's packet is
  ours.
- Checked by the test `injected_before_the_zone_in_waits_for_it` (a session against a local socket: nothing sent
  before the zone-in or before the timer, then the timer's datagram and the held one, then an injected batch at once).
  Not seen in game yet.
