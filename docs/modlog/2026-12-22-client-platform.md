## A mod can ask what it runs on (ours, 2026-12-22)
Nothing of retail's: the mod API is ours. `client.platform()` gives `{os, device}`: the system the client was built for
(`std::env::consts::OS`) and `computer`, `phone` or `tablet`. Every desktop build says `computer`, a handheld PC
included. For a mod that suits one kind of device to stay switched on everywhere and act only there. Tested in
`platform_names_the_device`.
