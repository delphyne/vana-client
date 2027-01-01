## Unused effect images are let go of (ours, 2027-01-01)

The effects registry keeps a library for every DAT it has loaded: models' files, zones, spells. It never dropped the
images parsed from them, each held as its DXT blocks and as decoded pixels though the GPU has its copy, so they grew for
the whole session. Ours, not retail's (a memory policy): every 10 seconds, while the images hold more than 64 MB, those
of files none was asked of for a minute go, the longest unused first (`Registry::trim_images`). An image's number and size
stay, and one asked for again is parsed from the file's bytes, which the library keeps. An image parsed ahead of its first
draw (a zone's, by the loader) is neither counted nor let go until it has been drawn.

Not bounded by this: the files' own bytes (205 MB of the 659 MB below), and the images' copies on the GPU, which stay
until the effects renderer goes. An image needed again is parsed and decoded in the frame that asks, as its first parse
is.

Measured on macOS with allocation stacks, before the change and 30 minutes into a session: 659 MB held by effect
libraries, of it 342 MB decoded pixels and 92 MB blocks. Checked by a test on three model files: what goes and in what
order, and that the images come back the same (`trimmed_images_come_back`).
