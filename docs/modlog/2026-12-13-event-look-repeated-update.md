## Event looks: a repeated 0x00E look (ours, 2026-12-13)

- Retail, build 30261204_0: op 0xb6 (FUN_100b1240) writes an event's look into the entity's own look fields (the
  race code +0xef, the parts +0xfc..+0x10a, each change marked in +0xf4 or +0x120 bit 0) and sets +0x130 bit 17.
  The 0x00E handler's look (FUN_1009b0d0 for kinds 1 and 7, the model word +0xfc inline for kind 0) compares each
  part with those same fields and writes the ones that differ. Nothing there tests +0x130 bit 17; the handler
  returns before the look only for an actor op 0xac 2 reserved (+0x138 bit 31). So a 0x00E that comes after op
  0xb6 puts the server's look back, part by part, whether or not the server's look changed.
- Seen in game, zone 258 event 0x161 (the scene after the Seekers of Adoulin 2-7-1 fight): three of the event's
  actors (indices 0x180..0x182) stood as the server's placeholder (race 1, face 1, no gear) with arms and heads
  stretched. The client's log: 12 actors asked for at once 0.17 s after the zone-in, three of those sends refused
  (the send queue held 21) and again at 2.23 s; asked a third time at 4.29 s and a fourth at 6.35 s, before the
  third's answer came (6.9 s). The event started on the first answer; the second answer, with the same look, came 0.7 s into the event and
  the three models were made again from it. Inferred, the client does not log op 0xb6: the event had dressed
  them in between (their stand motion had three regions before the second answer and two after, and the
  screenshots show the placeholder). The fourth actor
  the event dressed (index 0x17f) got no second 0x00E and kept its look. The scene's motion files are named by
  the script (bank 0, op 0x5b), so they are the costume's skeleton's, not the placeholder's.
- Ours, on purpose not retail's: while an event runs, a 0x00E whose look is the one that entity's last 0x00E had
  does not replace a look the event gave the actor since (`server_look_repeats`). A look that differs still does.
  The asks at once and their repeats are ours too (`event::actors_ready`), which is why the second answer comes.
- Not answerable from the client's code: whether the retail client meets this packet order (it asks for one
  actor at a time). A capture of the same scene on the retail client would show it.
- The send queue, build 30261204_0: FUN_100ddb50 (the room test) gives a slot while the ring's free count is at
  least the kept count, or to a registered id; FUN_100fde30 (the datagram builder) is where a slot the server's
  acknowledgement has reached is released. So slots come free when the next datagram is built, not when the
  acknowledgement arrives, and after a 20-packet datagram at the 2000 ms connect interval the queue refuses
  ordinary sends for two seconds. Ours matches both (`queue_room`, `MapSession::pending`).
- Ours, with the asks at once: an event asks for only as many actors as the queue has room for, less four slots,
  and for the others on later frames; and its list is cleared for a second ask only after three datagrams have
  gone out since the last ask as well as the 120 ticks (`event::actors_ready`). Before, 12 asks on top of the
  zone-in's 11 packets overflowed the 20 slots, the three that did not fit (and a c2s 0x01A after them) were
  dropped unsent, and the repeat that made the second answer went out before the first answer could have come.
