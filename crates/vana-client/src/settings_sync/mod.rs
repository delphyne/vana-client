//! The settings sync inside the client (the ios branch; not retail, not upstream): macros, mod settings and game
//! options kept the same on every machine through the private settings repo, as `tools/sync.py` in the workspace
//! does for the desktops with git. A phone has no git, so the repo is a tree of files held in memory, read from and
//! written to its host by a `Remote`, and the one thing kept between runs is the commit this machine's files last
//! matched, with its files.
//!
//! Compiled for iOS and for tests: the desktops sync with the Python tool, and the tests here run on a desktop.
#![cfg_attr(not(target_os = "ios"), allow(dead_code, unused_imports))]

mod github;
mod json;
pub mod mods;
mod rules;

pub use github::GitHub;
pub use rules::Paths;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The repo's files by path (`/` between the parts).
pub type Tree = BTreeMap<String, Vec<u8>>;

/// Where the repo lives.
pub trait Remote {
    /// The branch's newest commit and its files; none for a repo without commits.
    fn head(&mut self) -> anyhow::Result<Option<(String, Tree)>>;
    /// A commit of `new` on top of `parent`, whose files are `old`. The new commit, or none when the branch has
    /// moved off `parent` meanwhile (nothing is written then).
    fn push(&mut self, parent: &str, old: &Tree, new: &Tree, message: &str) -> anyhow::Result<Option<String>>;
}

/// What one sync did.
#[derive(Debug, Default)]
pub struct Report {
    /// This machine's first sync: the repo's files replaced its own (a copy of them is in `backup`).
    pub first: bool,
    /// Repo paths this machine changed, and live files the repo changed here.
    pub sent: Vec<String>,
    pub updated: Vec<String>,
    /// Live files removed here because the repo no longer has them and this machine had not changed them.
    pub removed: Vec<String>,
    /// Repo paths where this machine and another changed the same thing: the repo's won.
    pub clashes: Vec<String>,
    /// Where this machine's own versions were kept (a first sync's files, or the clashing ones).
    pub backup: Option<PathBuf>,
    /// The commit was made but the branch kept moving: the next sync sends it.
    pub unsent: bool,
    /// Lua mods switched on in the repo that are not installed here.
    pub missing_mods: Vec<String>,
}

/// A three-way merge of JSON values, key by key (`tools/sync.py`'s `merge3`): `o` is what both started from, `a`
/// this machine's, `b` the repo's; none is "not there". Where both changed the same thing the repo's is taken and
/// `clash` set (the Python tool stops there for a person to resolve; a phone has nobody at a terminal).
fn merge3(o: Option<&Value>, a: Option<&Value>, b: Option<&Value>, clash: &mut bool) -> Option<Value> {
    if a == b || b == o {
        return a.cloned();
    }
    if a == o {
        return b.cloned();
    }
    if let (Some(Value::Object(ma)), Some(Value::Object(mb))) = (a, b) {
        let mo = o.and_then(Value::as_object);
        let mut out = serde_json::Map::new();
        for k in ma.keys().chain(mb.keys().filter(|k| !ma.contains_key(*k))) {
            if let Some(v) = merge3(mo.and_then(|m| m.get(k)), ma.get(k), mb.get(k), clash) {
                out.insert(k.clone(), v);
            }
        }
        return Some(Value::Object(out));
    }
    // A list of {"name": ...} entries (config.json's mods): entry by entry, in a's order, b's new ones last.
    if let (Some(la), Some(lb)) = (named(a), named(b))
        && let Some(lo) = if o.is_none() { Some(Vec::new()) } else { named(o) }
    {
        fn find<'a>(l: &[(&str, &'a Value)], n: &str) -> Option<&'a Value> {
            l.iter().find(|x| x.0 == n).map(|x| x.1)
        }
        let mut out = Vec::new();
        for (n, m) in &la {
            if let Some(v) = merge3(find(&lo, n), Some(m), find(&lb, n), clash) {
                out.push(v);
            }
        }
        out.extend(lb.iter().filter(|(n, _)| find(&la, n).is_none() && find(&lo, n).is_none()).map(|x| x.1.clone()));
        return Some(Value::Array(out));
    }
    *clash = true;
    b.cloned()
}

/// A list's entries by name, when every one is an object with a name of its own.
fn named(v: Option<&Value>) -> Option<Vec<(&str, &Value)>> {
    let items: Vec<(&str, &Value)> =
        v?.as_array()?.iter().map(|m| Some((m.as_object()?.get("name")?.as_str()?, m))).collect::<Option<_>>()?;
    let mut names: Vec<&str> = items.iter().map(|x| x.0).collect();
    names.sort_unstable();
    names.windows(2).all(|w| w[0] != w[1]).then_some(items)
}

/// The repo's files with this machine's changes since `base` merged in, and the paths where both changed the same
/// thing (the repo's version stands there). JSON merges key by key; any other file is taken whole.
fn merge_trees(base: &Tree, ours: &Tree, theirs: &Tree) -> (Tree, Vec<String>) {
    let (mut out, mut clashes) = (theirs.clone(), Vec::new());
    for path in ours.keys().chain(base.keys()) {
        let (o, a, b) = (base.get(path), ours.get(path), theirs.get(path));
        if a == o || a == b {
            continue;
        }
        // This machine changed it. Unchanged in the repo: ours goes in.
        if b == o {
            match a {
                Some(a) => out.insert(path.clone(), a.clone()),
                None => out.remove(path),
            };
            continue;
        }
        // Removed in the repo, changed here: this machine's stays and goes back (its change is the later word).
        let (Some(a), Some(_)) = (a, b) else {
            if let Some(a) = a {
                out.insert(path.clone(), a.clone());
            }
            continue;
        };
        let (a, b) = (Some(a), b);
        let parse = |x: Option<&Vec<u8>>| x.and_then(|x| serde_json::from_slice::<Value>(x).ok());
        let merged = path.ends_with(".json").then(|| (parse(a), parse(b))).and_then(|(a, b)| {
            let mut clash = false;
            let v = merge3(parse(o).as_ref(), Some(&a?), Some(&b?), &mut clash)?;
            Some((json::repo(&v), clash))
        });
        match merged {
            Some((data, clash)) => {
                out.insert(path.clone(), data);
                if clash {
                    clashes.push(path.clone());
                }
            }
            // A macro file or another whole file changed both ways (or removed in the repo): the repo's stands.
            None => clashes.push(path.clone()),
        }
    }
    clashes.sort();
    clashes.dedup();
    (out, clashes)
}

/// A file the repo no longer has is removed here too, when this machine has not changed it since its last sync
/// (`ours` is what it would export, `base` what it last synced, `merged` the repo's files now with this machine's
/// changes). The desktops' tool never removes (a file deleted on one machine comes back from another); a phone
/// has no way to delete a file by hand, so without this it put back whatever another machine cleared out (the
/// user's choice, 2026-12-07). The repo paths removed.
fn remove_deleted(p: &Paths, base: &Tree, ours: &Tree, merged: &Tree) -> Vec<String> {
    let mut gone = Vec::new();
    for (path, was) in base.iter().filter(|(k, _)| !merged.contains_key(*k)) {
        let Some(live) = rules::live_path(p, path).filter(|l| l.is_file()) else { continue };
        if ours.get(path) != Some(was) {
            continue;
        }
        if std::fs::remove_file(&live).is_ok() {
            gone.push(path.clone());
            // Its folder too, once empty (a mod's settings folder with nothing left in it).
            if let Some(dir) = live.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
    gone
}

// What is kept between runs, in `<state>/`: `base` (the commit this machine's files matched after the last sync)
// and `files/`, that commit's files.

/// The commit this machine's files matched after its last sync, and that commit's files (none before a first sync).
pub fn known(state: &Path) -> Option<(String, Tree)> {
    load_state(state)
}

fn load_state(state: &Path) -> Option<(String, Tree)> {
    let sha = std::fs::read_to_string(state.join("base")).ok()?.trim().to_string();
    fn walk(dir: &Path, rel: &str, out: &mut Tree) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            let rel = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            if e.path().is_dir() {
                walk(&e.path(), &rel, out);
            } else if let Ok(data) = std::fs::read(e.path()) {
                out.insert(rel, data);
            }
        }
    }
    let mut tree = Tree::new();
    walk(&state.join("files"), "", &mut tree);
    (!sha.is_empty()).then_some((sha, tree))
}

/// `p` with the mods installed since the last sync named (`Paths::fresh_mods`): those here now that were not in
/// `<state>/installed` then. Before a first sync, or a first one with this list, none is taken for new.
fn with_fresh_mods(p: &Paths, state: &Path) -> Paths {
    let then: Option<std::collections::BTreeSet<String>> =
        std::fs::read_to_string(state.join("installed")).ok().map(|t| t.lines().map(str::to_string).collect());
    let now = rules::installed_mods(p);
    Paths { fresh_mods: then.map(|then| now.difference(&then).cloned().collect()).unwrap_or_default(), ..p.clone() }
}

/// The mods installed here now, kept for the next run's `with_fresh_mods`: written after an import, when the
/// config's entry for each of them is the repo's.
fn save_installed(p: &Paths, state: &Path) {
    let names: Vec<String> = rules::installed_mods(p).into_iter().collect();
    let _ = std::fs::write(state.join("installed"), names.join("\n"));
}

fn save_state(state: &Path, sha: &str, tree: &Tree) -> anyhow::Result<()> {
    // The commit's name goes last: a run cut short in between leaves no `base`, and the next one starts as a
    // first sync would (the repo's files adopted, this machine's kept in a backup).
    let _ = std::fs::remove_file(state.join("base"));
    let files = state.join("files");
    let _ = std::fs::remove_dir_all(&files);
    for (rel, data) in tree {
        let path = rel.split('/').fold(files.clone(), |d, x| d.join(x));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, data)?;
    }
    std::fs::write(state.join("base"), sha)?;
    Ok(())
}

fn message(what: &str, name: &str, changed: &[String]) -> String {
    let mut body = changed.iter().take(30).cloned().collect::<Vec<_>>().join("\n");
    if changed.len() > 30 {
        body.push_str(&format!("\n... and {} more", changed.len() - 30));
    }
    format!("{what} from {name}: {} file(s)\n\n{body}", changed.len())
}

/// One sync: this machine's changes since its last sync merged with the repo's, the result written here and sent.
/// `state`: the folder for what is kept between runs; `name`: this machine in the commit messages; `stamp`: the
/// time, for a backup folder's name (`sync-backup-<stamp>` in the data folder). The client must not be reading or
/// writing the live files meanwhile. An error leaves everything as it was (no network, say: play goes on with
/// this machine's files and the next sync sends them).
pub fn sync(p: &Paths, remote: &mut dyn Remote, state: &Path, name: &str, stamp: &str) -> anyhow::Result<Report> {
    let p = &with_fresh_mods(p, state);
    let Some((mut head, mut theirs)) = remote.head()? else {
        anyhow::bail!("the settings repo has no data yet: seed it from a desktop (make sync SEED=all)")
    };
    rules::load_rules(&theirs)?;
    let mut report = Report::default();
    let backup = format!("sync-backup-{stamp}");
    let (base, ours) = match load_state(state) {
        Some((_, base)) => {
            let mut ours = base.clone();
            rules::export(p, &mut ours)?;
            (base, ours)
        }
        // A first sync adopts the repo: this machine's files are saved, the repo's replace them, and what this
        // machine has that the repo lacks is then added.
        None => {
            report.first = true;
            report.backup = Some(rules::backup(p, &theirs, &backup)?);
            rules::import(p, &theirs, true)?;
            let mut ours = theirs.clone();
            rules::export(p, &mut ours)?;
            (theirs.clone(), ours)
        }
    };
    for attempt in 0.. {
        let (merged, clashes) = merge_trees(&base, &ours, &theirs);
        if attempt == 0 {
            // This machine's version of each clashing file is kept before the repo's replaces it.
            for path in &clashes {
                if let Some(mine) = ours.get(path) {
                    let dst = path.split('/').fold(p.data.join(&backup).join("repo"), |d, x| d.join(x));
                    if let Some(dir) = dst.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    std::fs::write(dst, mine)?;
                    report.backup = Some(p.data.join(&backup));
                }
            }
            report.clashes = clashes;
        }
        let sent: Vec<String> =
            merged.iter().filter(|(k, v)| theirs.get(*k) != Some(*v)).map(|(k, _)| k.clone()).collect();
        if sent.is_empty() && merged.len() == theirs.len() {
            report.removed = remove_deleted(p, &base, &ours, &merged);
            report.updated = rules::import(p, &merged, true)?;
            save_state(state, &head, &merged)?;
            save_installed(p, state);
            report.missing_mods = rules::missing_mods(p, &merged);
            break;
        }
        let what = if report.first { "first sync" } else { "sync" };
        match remote.push(&head, &theirs, &merged, &message(what, name, &sent)) {
            Ok(Some(sha)) => {
                report.removed = remove_deleted(p, &base, &ours, &merged);
                report.updated = rules::import(p, &merged, true)?;
                save_state(state, &sha, &merged)?;
                save_installed(p, state);
                report.sent = sent;
                report.missing_mods = rules::missing_mods(p, &merged);
                break;
            }
            // Another machine pushed in between: its files are merged in and the push tried again.
            Ok(None) if attempt < 3 => match remote.head()? {
                Some(next) => (head, theirs) = next,
                None => anyhow::bail!("the settings repo lost its commits during the sync"),
            },
            // Not sent (the branch kept moving, or the host refused): the repo's files as last read are taken
            // here, and this machine's changes, still in its live files, go with the next sync.
            other => {
                if let Err(e) = other {
                    log::warn!("settings sync: not sent: {e:#}");
                }
                report.removed = remove_deleted(p, &base, &ours, &merged);
                report.updated = rules::import(p, &merged, true)?;
                save_state(state, &head, &theirs)?;
                save_installed(p, state);
                report.unsent = true;
                break;
            }
        }
    }
    Ok(report)
}

/// This machine's changes since its last sync sent to the repo, and nothing taken from it: for while the client
/// is running (a phone going to the background), when its live files must not change under it. What is kept
/// between runs is left as it was, so the next whole sync still sees the same changes as this machine's, finds
/// them in the repo already, and takes in what the others changed. The repo paths sent.
pub fn send(p: &Paths, remote: &mut dyn Remote, state: &Path, name: &str) -> anyhow::Result<Vec<String>> {
    let p = &with_fresh_mods(p, state);
    let Some((_, base)) = load_state(state) else { return Ok(Vec::new()) };
    let mut ours = base.clone();
    rules::export(p, &mut ours)?;
    if ours == base {
        return Ok(Vec::new());
    }
    for _ in 0..3 {
        let Some((head, theirs)) = remote.head()? else { anyhow::bail!("the settings repo has no data") };
        let (merged, _) = merge_trees(&base, &ours, &theirs);
        let sent: Vec<String> =
            merged.iter().filter(|(k, v)| theirs.get(*k) != Some(*v)).map(|(k, _)| k.clone()).collect();
        if sent.is_empty() || remote.push(&head, &theirs, &merged, &message("sync", name, &sent))?.is_some() {
            return Ok(sent);
        }
    }
    anyhow::bail!("the settings repo's branch kept moving")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A repo in memory: its commits' trees, newest last.
    #[derive(Default)]
    struct Fake {
        commits: Vec<Tree>,
        messages: Vec<String>,
        /// Commits another machine slips in at the next pushes (each makes that push find the branch moved).
        races: Vec<Tree>,
    }

    impl Remote for Fake {
        fn head(&mut self) -> anyhow::Result<Option<(String, Tree)>> {
            Ok(self.commits.last().map(|t| (self.commits.len().to_string(), t.clone())))
        }

        fn push(&mut self, parent: &str, _old: &Tree, new: &Tree, message: &str) -> anyhow::Result<Option<String>> {
            if let Some(t) = self.races.pop() {
                self.commits.push(t);
            }
            if parent != self.commits.len().to_string() {
                return Ok(None);
            }
            self.commits.push(new.clone());
            self.messages.push(message.to_string());
            Ok(Some(self.commits.len().to_string()))
        }
    }

    fn text(v: Value) -> Vec<u8> {
        json::repo(&v)
    }

    /// A machine: a scratch folder with a config, mod-data, a mods folder and a USER folder.
    struct Machine {
        root: PathBuf,
        p: Paths,
        runs: u32,
    }

    impl Machine {
        fn new(config: Value) -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let root = std::env::temp_dir().join(format!(
                "vana-settings-sync-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&root);
            let p = Paths {
                config: root.join("data/config.json"),
                data: root.join("data"),
                mods: root.join("data/mods"),
                user: Some(root.join("game/FINAL FANTASY XI/USER")),
                fresh_mods: Default::default(),
            };
            std::fs::create_dir_all(&p.mods).unwrap();
            std::fs::write(&p.config, json::live(&config)).unwrap();
            Machine { root, p, runs: 0 }
        }

        fn write(&self, rel: &str, data: &[u8]) {
            let path = self.root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }

        fn json(&self, rel: &str) -> Value {
            serde_json::from_slice(&std::fs::read(self.root.join(rel)).unwrap()).unwrap()
        }

        fn sync(&mut self, remote: &mut Fake) -> Report {
            self.runs += 1;
            sync(&self.p, remote, &self.root.join("state"), "phone", &self.runs.to_string()).unwrap()
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn rules() -> Vec<u8> {
        text(json!({
            "user_files": ["mcr*.dat", "es*.dat"],
            "mod_data_skip": ["watch.json"],
            "mod_local_keys": {"map": {"settings*.json": ["size"]}},
            "config_shared": ["game", "mods", "language"],
            "game_local_ids": ["0x43"],
            "pack_patterns": ["*-hd-*"],
        }))
    }

    /// A repo as a desktop seeded it.
    fn seeded() -> Fake {
        let tree = Tree::from([
            ("sync.json".to_string(), rules()),
            ("USER/1a2b/mcr.dat".to_string(), b"desk macros".to_vec()),
            ("mod-data/map/settings.json".to_string(), text(json!({"zoom": 2, "follow": true}))),
            ("mod-data/map/files/notes.txt".to_string(), b"desk notes".to_vec()),
            (
                rules::SHARED_CONFIG.to_string(),
                text(json!({
                    "game": {"global": {"0x10": 1}, "characters": {}},
                    "language": "en",
                    "mods": [{"name": "map", "enabled": true}, {"name": "pop", "enabled": true}],
                })),
            ),
        ]);
        Fake { commits: vec![tree], ..Fake::default() }
    }

    fn phone() -> Machine {
        let m = Machine::new(json!({
            "game": {"global": {"0x10": 5, "0x43": 7}, "characters": {}},
            "language": "ja",
            "window": [100, 200],
            "mods": [{"name": "map", "enabled": false}, {"name": "x-hd-pack", "enabled": true}],
        }));
        std::fs::create_dir_all(m.p.mods.join("map")).unwrap();
        std::fs::write(m.p.mods.join("map/mod.toml"), "").unwrap();
        std::fs::create_dir_all(m.p.mods.join("x-hd-pack")).unwrap();
        m.write("data/mod-data/map/settings.json", &json::live(&json!({"zoom": 9, "size": [3, 4]})));
        m.write("data/mod-data/watch.json", b"{}");
        m.write("game/FINAL FANTASY XI/USER/1a2b/mcr.dat", b"phone macros");
        m.write("game/FINAL FANTASY XI/USER/1a2b/other.bin", b"not shared");
        m
    }

    #[test]
    fn a_first_sync_adopts_the_repo_and_keeps_what_is_the_machines() {
        let (mut repo, mut m) = (seeded(), phone());
        let r = m.sync(&mut repo);
        assert!(r.first && r.clashes.is_empty());
        // The repo's files are here; the layout key, the per-machine option, the other fields and the pack stay.
        assert_eq!(std::fs::read(m.root.join("game/FINAL FANTASY XI/USER/1a2b/mcr.dat")).unwrap(), b"desk macros");
        assert_eq!(m.json("data/mod-data/map/settings.json"), json!({"zoom": 2, "follow": true, "size": [3, 4]}));
        assert_eq!(std::fs::read(m.root.join("data/mod-data/map/files/notes.txt")).unwrap(), b"desk notes");
        let cfg = m.json("data/config.json");
        assert_eq!(cfg["game"]["global"], json!({"0x10": 1, "0x43": 7}));
        assert_eq!((&cfg["language"], &cfg["window"]), (&json!("en"), &json!([100, 200])));
        // pop is on in the repo but not installed here: left out of this config, named, and still on in the repo.
        assert_eq!(cfg["mods"], json!([{"name": "map", "enabled": true}, {"name": "x-hd-pack", "enabled": true}]));
        assert_eq!(r.missing_mods, ["pop"]);
        // What the machine had is in the backup, and nothing of it reached the repo.
        let kept = r.backup.unwrap();
        assert_eq!(std::fs::read(kept.join("USER/1a2b/mcr.dat")).unwrap(), b"phone macros");
        assert!(kept.join("config.json").is_file() && kept.join("mod-data/map/settings.json").is_file());
        assert_eq!(repo.commits.len(), 1);
        let shared: Value = serde_json::from_slice(&repo.commits[0][rules::SHARED_CONFIG]).unwrap();
        assert_eq!(shared["mods"][1], json!({"name": "pop", "enabled": true}));
        // A second sync has nothing to do.
        let r = m.sync(&mut repo);
        assert!(!r.first && r.sent.is_empty() && r.updated.is_empty() && repo.commits.len() == 1);
    }

    #[test]
    fn changes_travel_both_ways_and_different_keys_merge() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        // Here: a macro file and one mod setting. Elsewhere: another setting of the same file, and the language.
        m.write("game/FINAL FANTASY XI/USER/1a2b/mcr.dat", b"new phone macros");
        m.write("data/mod-data/map/settings.json", &json::live(&json!({"zoom": 4, "follow": true, "size": [9, 9]})));
        let mut desk = repo.commits[0].clone();
        desk.insert("mod-data/map/settings.json".into(), text(json!({"zoom": 2, "follow": false})));
        let mut shared: Value = serde_json::from_slice(&desk[rules::SHARED_CONFIG]).unwrap();
        shared["language"] = json!("fr");
        desk.insert(rules::SHARED_CONFIG.into(), text(shared));
        repo.commits.push(desk);
        let r = m.sync(&mut repo);
        assert!(r.clashes.is_empty() && !r.unsent);
        assert_eq!(r.sent, ["USER/1a2b/mcr.dat", "mod-data/map/settings.json"]);
        assert_eq!(m.json("data/mod-data/map/settings.json"), json!({"zoom": 4, "follow": false, "size": [9, 9]}));
        assert_eq!(m.json("data/config.json")["language"], json!("fr"));
        let head = repo.commits.last().unwrap();
        assert_eq!(head["USER/1a2b/mcr.dat"], b"new phone macros");
        // The layout key never reaches the repo, and the file there is in the repo's form.
        assert_eq!(head["mod-data/map/settings.json"], text(json!({"zoom": 4, "follow": false})));
        assert!(repo.messages[0].starts_with("sync from phone: 2 file(s)\n\nUSER/1a2b/mcr.dat\n"));
    }

    #[test]
    fn the_same_thing_changed_both_ways_is_the_repos_with_this_machines_kept() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        m.write("game/FINAL FANTASY XI/USER/1a2b/mcr.dat", b"phone macros 2");
        m.write("data/mod-data/map/settings.json", &json::live(&json!({"zoom": 5, "follow": true, "extra": 1})));
        let mut desk = repo.commits[0].clone();
        desk.insert("USER/1a2b/mcr.dat".into(), b"desk macros 2".to_vec());
        desk.insert("mod-data/map/settings.json".into(), text(json!({"zoom": 6, "follow": true})));
        repo.commits.push(desk);
        let r = m.sync(&mut repo);
        assert_eq!(r.clashes, ["USER/1a2b/mcr.dat", "mod-data/map/settings.json"]);
        // The repo's zoom and macros stand; the key only this machine touched still goes in.
        assert_eq!(std::fs::read(m.root.join("game/FINAL FANTASY XI/USER/1a2b/mcr.dat")).unwrap(), b"desk macros 2");
        assert_eq!(m.json("data/mod-data/map/settings.json")["zoom"], json!(6));
        let head = repo.commits.last().unwrap();
        assert_eq!(head["mod-data/map/settings.json"], text(json!({"zoom": 6, "follow": true, "extra": 1})));
        assert_eq!(head["USER/1a2b/mcr.dat"], b"desk macros 2");
        let kept = r.backup.unwrap().join("repo");
        assert_eq!(std::fs::read(kept.join("USER/1a2b/mcr.dat")).unwrap(), b"phone macros 2");
        assert!(
            String::from_utf8(std::fs::read(kept.join("mod-data/map/settings.json")).unwrap())
                .unwrap()
                .contains("\"zoom\": 5")
        );
    }

    #[test]
    fn a_push_that_loses_a_race_merges_the_other_machines_commit_and_goes_again() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        m.write("game/FINAL FANTASY XI/USER/1a2b/es0.dat", b"phone sets");
        let mut desk = repo.commits[0].clone();
        desk.insert("USER/1a2b/mcr2.dat".into(), b"desk macros, book 2".to_vec());
        repo.races.push(desk);
        let r = m.sync(&mut repo);
        assert!(!r.unsent && r.sent == ["USER/1a2b/es0.dat"]);
        let head = repo.commits.last().unwrap();
        assert!(head.contains_key("USER/1a2b/es0.dat") && head.contains_key("USER/1a2b/mcr2.dat"));
        assert_eq!(
            std::fs::read(m.root.join("game/FINAL FANTASY XI/USER/1a2b/mcr2.dat")).unwrap(),
            b"desk macros, book 2"
        );
        let r = m.sync(&mut repo);
        assert!(r.sent.is_empty() && r.updated.is_empty());
    }

    #[test]
    fn sending_alone_changes_nothing_here_and_the_next_sync_takes_the_others_in() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        let state = m.root.join("state");
        // Nothing changed here: no commit.
        assert!(send(&m.p, &mut repo, &state, "phone").unwrap().is_empty() && repo.commits.len() == 1);
        // A macro file changed here while another machine changed the language.
        m.write("game/FINAL FANTASY XI/USER/1a2b/mcr.dat", b"phone macros, later");
        let mut desk = repo.commits[0].clone();
        let mut shared: Value = serde_json::from_slice(&desk[rules::SHARED_CONFIG]).unwrap();
        shared["language"] = json!("fr");
        desk.insert(rules::SHARED_CONFIG.into(), text(shared));
        repo.commits.push(desk);
        assert_eq!(send(&m.p, &mut repo, &state, "phone").unwrap(), ["USER/1a2b/mcr.dat"]);
        assert_eq!(repo.commits.last().unwrap()["USER/1a2b/mcr.dat"], b"phone macros, later");
        // The other machine's change is not here yet, and sending again sends nothing.
        assert_eq!(m.json("data/config.json")["language"], json!("en"));
        assert!(send(&m.p, &mut repo, &state, "phone").unwrap().is_empty());
        // The whole sync then takes it in and has nothing of its own left to send.
        let commits = repo.commits.len();
        let r = m.sync(&mut repo);
        assert!(r.sent.is_empty() && r.clashes.is_empty() && repo.commits.len() == commits, "{r:?}");
        assert_eq!(m.json("data/config.json")["language"], json!("fr"));
    }

    #[test]
    fn a_mod_installed_since_the_last_sync_takes_the_repos_entry_not_the_clients_default() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        // pop, on in the repo, is installed here now, and the client has listed it its own way: first, and off.
        std::fs::create_dir_all(m.p.mods.join("pop")).unwrap();
        std::fs::write(m.p.mods.join("pop/mod.toml"), "").unwrap();
        let mut cfg = m.json("data/config.json");
        cfg["mods"].as_array_mut().unwrap().insert(0, json!({"name": "pop", "enabled": false}));
        m.write("data/config.json", &json::live(&cfg));
        // Sending alone sends nothing of it, and the whole sync leaves the repo as it was and switches it on here.
        assert!(send(&m.p, &mut repo, &m.root.join("state"), "phone").unwrap().is_empty());
        let r = m.sync(&mut repo);
        assert!(r.sent.is_empty() && repo.commits.len() == 1 && r.missing_mods.is_empty(), "{r:?}");
        assert_eq!(
            m.json("data/config.json")["mods"],
            json!([{"name": "map", "enabled": true}, {"name": "pop", "enabled": true}, {"name": "x-hd-pack", "enabled": true}])
        );
        // From then on it is this machine's like any other: switched off here, it goes off in the repo.
        let mut cfg = m.json("data/config.json");
        cfg["mods"][1]["enabled"] = json!(false);
        m.write("data/config.json", &json::live(&cfg));
        assert_eq!(m.sync(&mut repo).sent, [rules::SHARED_CONFIG]);
        let shared: Value = serde_json::from_slice(&repo.commits.last().unwrap()[rules::SHARED_CONFIG]).unwrap();
        assert_eq!(shared["mods"][1], json!({"name": "pop", "enabled": false}));
    }

    #[test]
    fn a_file_removed_in_the_repo_goes_here_too_unless_this_machine_changed_it() {
        let (mut repo, mut m) = (seeded(), phone());
        m.write("game/FINAL FANTASY XI/USER/1a2b/es0.dat", b"phone sets");
        m.sync(&mut repo);
        // Another machine clears out the mod's notes, the macros and the equipment sets.
        let mut desk = repo.commits.last().unwrap().clone();
        for gone in ["mod-data/map/files/notes.txt", "USER/1a2b/mcr.dat", "USER/1a2b/es0.dat"] {
            assert!(desk.remove(gone).is_some());
        }
        repo.commits.push(desk);
        // The phone had changed its equipment sets meanwhile, and nothing else.
        m.write("game/FINAL FANTASY XI/USER/1a2b/es0.dat", b"phone sets, edited");
        let r = m.sync(&mut repo);
        assert_eq!(r.removed, ["USER/1a2b/mcr.dat", "mod-data/map/files/notes.txt"]);
        assert!(!m.root.join("game/FINAL FANTASY XI/USER/1a2b/mcr.dat").exists());
        assert!(
            !m.root.join("data/mod-data/map/files").exists()
                && m.root.join("data/mod-data/map/settings.json").is_file()
        );
        // The edited file stays and goes back to the repo; the removed ones do not come back.
        assert_eq!((r.sent, r.clashes), (vec!["USER/1a2b/es0.dat".to_string()], Vec::<String>::new()));
        let head = repo.commits.last().unwrap();
        assert_eq!(head["USER/1a2b/es0.dat"], b"phone sets, edited");
        assert!(!head.contains_key("USER/1a2b/mcr.dat") && !head.contains_key("mod-data/map/files/notes.txt"));
        let commits = repo.commits.len();
        let r = m.sync(&mut repo);
        assert!(r.sent.is_empty() && r.removed.is_empty() && repo.commits.len() == commits);
    }

    #[test]
    fn a_mod_switched_on_here_and_another_elsewhere_both_stay() {
        let (mut repo, mut m) = (seeded(), phone());
        m.sync(&mut repo);
        // Here a new mod is installed and switched on; elsewhere pop is switched off.
        std::fs::create_dir_all(m.p.mods.join("clock")).unwrap();
        std::fs::write(m.p.mods.join("clock/mod.toml"), "").unwrap();
        let mut cfg = m.json("data/config.json");
        cfg["mods"].as_array_mut().unwrap().insert(1, json!({"name": "clock", "enabled": true}));
        m.write("data/config.json", &json::live(&cfg));
        let mut desk = repo.commits[0].clone();
        let mut shared: Value = serde_json::from_slice(&desk[rules::SHARED_CONFIG]).unwrap();
        shared["mods"][1]["enabled"] = json!(false);
        desk.insert(rules::SHARED_CONFIG.into(), text(shared));
        repo.commits.push(desk);
        let r = m.sync(&mut repo);
        assert!(r.clashes.is_empty());
        let shared: Value = serde_json::from_slice(&repo.commits.last().unwrap()[rules::SHARED_CONFIG]).unwrap();
        assert_eq!(
            shared["mods"],
            json!([{"name": "map", "enabled": true}, {"name": "pop", "enabled": false}, {"name": "clock", "enabled": true}])
        );
        assert!(r.missing_mods.is_empty());
    }

    #[test]
    fn a_repo_without_data_or_rules_is_refused_and_nothing_changes() {
        let mut m = phone();
        assert!(sync(&m.p, &mut Fake::default(), &m.root.join("state"), "phone", "1").is_err());
        let mut bare =
            Fake { commits: vec![Tree::from([("README.md".to_string(), b"hi".to_vec())])], ..Fake::default() };
        assert!(sync(&m.p, &mut bare, &m.root.join("state"), "phone", "1").is_err());
        assert_eq!(m.json("data/config.json")["language"], json!("ja"));
        assert!(!m.root.join("state").exists());
        // And then a seeded one works as a first sync.
        assert!(m.sync(&mut seeded()).first);
    }

    /// Against the Python tool on a real machine (not run by default): exports the machine named by the
    /// environment onto a copy of the settings repo and writes the result to VANA_SYNC_OUT, for a `diff -r` with
    /// what `tools/sync.py`'s export makes of the same folders.
    #[test]
    #[ignore]
    fn parity_export() {
        let var = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set")));
        let (repo, out) = (var("VANA_SYNC_REPO"), var("VANA_SYNC_OUT"));
        let p = Paths {
            config: var("VANA_SYNC_CONFIG"),
            data: var("VANA_SYNC_DATA"),
            mods: var("VANA_SYNC_DATA").join("mods"),
            user: Some(var("VANA_SYNC_GAME").join("FINAL FANTASY XI").join("USER")),
            fresh_mods: Default::default(),
        };
        std::fs::write(repo.join("base"), "x").unwrap();
        let (_, mut tree) = load_state(&repo).unwrap();
        let changed = rules::export(&p, &mut tree).unwrap();
        println!("changed: {changed:#?}");
        println!("would import: {:#?}", rules::import(&p, &tree, false).unwrap());
        save_state(&out, "x", &tree).unwrap();
    }

    #[test]
    fn fnmatch_is_pythons() {
        for (name, pat, want) in [
            ("mcr12.dat", "mcr*.dat", true),
            ("mcr.dat", "mcr*.dat", true),
            ("xmcr.dat", "mcr*.dat", false),
            ("a.json", "?.json", true),
            ("ab.json", "?.json", false),
            ("es3.dat", "es[0-9].dat", true),
            ("esx.dat", "es[!0-9].dat", true),
            ("es3.dat", "es[!0-9].dat", false),
            ("Mcr.dat", "mcr.dat", false),
            ("a[b", "a[b", true),
        ] {
            assert_eq!(rules::fnmatch(name, pat), want, "{name} against {pat}");
        }
    }
}
