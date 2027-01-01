## Unused effect files let go of their bytes (ours, 2027-01-01)

The effects registry keeps a library for every DAT it has loaded: each model's files, zones, spells. It never dropped
one, so the files and the images parsed from them grew for the whole session. Ours, not retail's (a memory policy):
every 10 seconds, while the libraries hold more than 192 MB, those nothing has read for a minute let go of their file
and images, the longest unread first (`Registry::trim`). DAT 0, the zone's and the sub-area's stay, and the zone's while
an event shows another area. The library itself stays, with its tree, generators, image names and parsed meshes, so
every index into it holds; the next read of its bytes reads the file again, on the thread that asks. A read that fails
is tried again after a second. A file that changed on disk meanwhile (a pack installed while the game runs) reads as
empty, with a warning in the log, since the library's tree holds ranges into the old one: a zone's gets a new library
when the zone is next loaded; of another file, what was not parsed before then does not play until the client is started
again.

Retail drops unused files too, by another rule (30261204_0). A resource's u16 @0x18 is a use count in its low 15 bits,
with bit 15 set when a file is asked for. Before it makes a resource, FUN_10071360 checks the room its heap reports
(FUN_10029150; what that measures is inferred from its use here) against twice the payload's size, and the number of
live resources (FUN_10074230 up, FUN_10074270 down) against 52428.8, 80 % of a table of 65,536. Past either, it calls
FUN_100741b0 four times, which frees the first loaded file whose u16 is 0 (FUN_10073c10). Ours has no such counts, so it
goes by the time of the last read and a byte budget.

Images already on the GPU stay there until the effects renderer goes: this bounds the client's own memory, not the
GPU's.

Measured on macOS with allocation stacks, before the change and 30 minutes into a session: 659 MB held by effect
libraries. On 697 model files with their images (455 MB) a trim leaves 191 MB, and a reread takes 0.6 ms at worst with
the files in the system's cache; from a cold disk it was not measured.

Checked by tests: a zone's and a model file's effects played for 3600 ticks give the same element writes with every
library let go of after every tick (`trimmed_libraries_play_the_same`); what goes, in what order, and what a reread
gives (`trim_lets_go_and_reads_again`); the zone kept behind an event's area (`the_zone_is_kept_while_an_area_shows`);
and a changed file's payloads give nothing (`a_changed_file_gives_nothing`).
