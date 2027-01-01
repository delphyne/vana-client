## Unused effect files let go of their bytes (ours, 2027-01-01)

The effects registry keeps a library for every DAT it has loaded: each model's files, zones, spells. It never dropped
one, so the files and the images parsed from them grew for the whole session. Ours, not retail's (a memory policy):
every 10 seconds, while the libraries hold more than 192 MB, those nothing has read for a minute let go of their file
and images, the longest unread first (`Registry::trim`). DAT 0, the zone's and the sub-area's stay. The library itself
stays, with its tree, generators and parsed meshes, so every index into it holds; the next read of its bytes reads the
file again. A file that changed on disk meanwhile (a pack installed while the game runs) reads as zeros of the same
length, with a warning in the log, since the library's tree holds ranges into the old one.

Images already on the GPU stay there until the effects renderer goes: this bounds the client's own memory, not the
GPU's.

Measured on macOS with allocation stacks, before the change and 30 minutes into a session: 659 MB held by effect
libraries. On 697 model files with their images (455 MB) a trim leaves 191 MB, and a reread takes 0.6 ms at worst.
Checked by tests: a zone's and a model file's effects played for 3600 ticks give the same element writes with every
library let go of after every tick (`trimmed_libraries_play_the_same`), and what goes, in what order, and what a
reread gives (`trim_lets_go_and_reads_again`).
