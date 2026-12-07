//! What is shared and what stays on the machine: `tools/sync.py`'s export and import (the workspace's settings
//! sync), on a tree held in memory in place of a git checkout. The rules themselves are the repo's `sync.json`.
//! Each function here is the Python one of the same name and is kept to its behaviour, quirks included, so a
//! phone and a desktop make the same files.

use super::{Tree, json};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const SHARED_CONFIG: &str = "config.shared.json";

/// This machine's folders.
#[derive(Clone)]
pub struct Paths {
    /// The client's config.json.
    pub config: PathBuf,
    /// The data folder (mod-data/ is in it, and the backups go there).
    pub data: PathBuf,
    pub mods: PathBuf,
    /// `<game_dir>/FINAL FANTASY XI/USER`, when the game folder is known.
    pub user: Option<PathBuf>,
    /// Lua mods installed here since this machine's last sync (`sync` fills it in). The client gives a mod it
    /// finds new an entry of its own making (on or off by the mod's default, in the order it found it, nothing
    /// else), and that is not this machine's choice: for these the repo's entry stands, as for a mod that is not
    /// installed. Without this a phone's first commit switched a mod off for every machine and dropped another's
    /// per-character setting (2026-12-07).
    pub fresh_mods: BTreeSet<String>,
}

impl Paths {
    fn mod_data(&self) -> PathBuf {
        self.data.join("mod-data")
    }

    fn cfg(&self) -> Map<String, Value> {
        read_json(&self.config).and_then(|v| v.as_object().cloned()).unwrap_or_default()
    }
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn parse(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice(bytes).ok()
}

/// Writes `data` to `dst` unless it already holds it; whether it differed. Never through a half file.
fn put(dst: &Path, data: &[u8], write: bool) -> bool {
    if std::fs::read(dst).is_ok_and(|old| old == data) {
        return false;
    }
    if write {
        if let Some(dir) = dst.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = dst.with_file_name(format!("{}.sync-tmp", dst.file_name().unwrap_or_default().to_string_lossy()));
        if std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, dst)).is_err() {
            log::warn!("settings sync: {} could not be written", dst.display());
        }
    }
    true
}

/// The tree's file at `path` set to `data`; whether it differed.
fn put_tree(tree: &mut Tree, path: String, data: Vec<u8>) -> bool {
    if tree.get(&path) == Some(&data) {
        return false;
    }
    tree.insert(path, data);
    true
}

/// Python's `fnmatch.fnmatchcase`: `*`, `?` and `[...]` (with `!` to negate), the case as written.
pub fn fnmatch(name: &str, pattern: &str) -> bool {
    fn go(n: &[char], p: &[char]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some(('*', rest)) => (0..=n.len()).any(|i| go(&n[i..], rest)),
            Some(('?', rest)) => !n.is_empty() && go(&n[1..], rest),
            Some(('[', rest)) => {
                // The set ends at the first `]` after its first character; with none, `[` is itself.
                let start = usize::from(rest.first() == Some(&'!'));
                let Some(end) = rest.iter().skip(start + 1).position(|c| *c == ']').map(|i| i + start + 1) else {
                    return n.first() == Some(&'[') && go(&n[1..], rest);
                };
                let Some((c, more)) = n.split_first() else { return false };
                let set = &rest[start..end];
                let mut hit = false;
                let mut i = 0;
                while i < set.len() {
                    if i + 2 < set.len() && set[i + 1] == '-' {
                        hit |= set[i] <= *c && *c <= set[i + 2];
                        i += 3;
                    } else {
                        hit |= set[i] == *c;
                        i += 1;
                    }
                }
                hit != (start == 1) && go(more, &rest[end + 1..])
            }
            Some((c, rest)) => n.first() == Some(c) && go(&n[1..], rest),
        }
    }
    go(&name.chars().collect::<Vec<_>>(), &pattern.chars().collect::<Vec<_>>())
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn matches(name: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| fnmatch(name, p))
}

/// The repo's `sync.json`, without which the tree is not the settings repo.
pub fn load_rules(tree: &Tree) -> anyhow::Result<Value> {
    tree.get("sync.json")
        .and_then(|b| parse(b))
        .filter(Value::is_object)
        .ok_or_else(|| anyhow::anyhow!("sync.json is missing or unreadable: this is not the settings repo"))
}

fn pack_names(tree: &Tree) -> BTreeSet<String> {
    let packs = tree.get("packs.json").and_then(|b| parse(b));
    packs
        .as_ref()
        .and_then(|p| p.get("packs"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|p| p.get("name")?.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

// USER: macros, equipment sets and the other per-character files, whole.

fn hex_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn sorted_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

fn export_user(p: &Paths, rules: &Value, tree: &mut Tree) -> Vec<String> {
    let (Some(root), patterns) = (p.user.as_ref(), strings(rules.get("user_files"))) else { return Vec::new() };
    let mut out = Vec::new();
    for cid in sorted_names(root).into_iter().filter(|d| hex_name(d) && root.join(d).is_dir()) {
        for name in sorted_names(&root.join(&cid)) {
            let file = root.join(&cid).join(&name);
            if file.is_file()
                && matches(&name, &patterns)
                && let Ok(data) = std::fs::read(&file)
            {
                let rel = format!("USER/{cid}/{name}");
                if put_tree(tree, rel.clone(), data) {
                    out.push(rel);
                }
            }
        }
    }
    out
}

fn import_user(p: &Paths, rules: &Value, tree: &Tree, write: bool) -> Vec<String> {
    let patterns = strings(rules.get("user_files"));
    let mut out = Vec::new();
    for (rel, data) in tree.range("USER/".to_string()..).take_while(|(k, _)| k.starts_with("USER/")) {
        let parts: Vec<&str> = rel.split('/').collect();
        let [_, cid, name] = parts[..] else { continue };
        if !hex_name(cid) || !matches(name, &patterns) {
            continue;
        }
        let Some(live) = p.user.as_ref() else {
            log::warn!("settings sync: the game folder is not known: macros not imported");
            return Vec::new();
        };
        if put(&live.join(cid).join(name), data, write) {
            out.push(rel.clone());
        }
    }
    out
}

// mod-data: each mod's settings and storage, minus the layout keys.

fn local_keys(rules: &Value, mod_name: &str, file: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let pats = rules.get("mod_local_keys").and_then(|m| m.get(mod_name)).and_then(Value::as_object);
    for (pat, ks) in pats.into_iter().flatten() {
        if fnmatch(file, pat) {
            keys.extend(strings(Some(ks)));
        }
    }
    keys
}

/// One synced file of a mod-data folder: the mod ("" at the top), its name under the mod's folder, and whether it
/// is JSON (read and written through the rules) or one of a mod's own `files/`.
struct ModFile {
    mod_name: String,
    name: String,
    json: bool,
}

impl ModFile {
    fn rel(&self) -> String {
        if self.mod_name.is_empty() {
            format!("mod-data/{}", self.name)
        } else {
            format!("mod-data/{}/{}", self.mod_name, self.name)
        }
    }
}

/// What `mod_data_files` yields for a path under mod-data/ (`parts`: its components), if it is synced at all.
fn mod_file(parts: &[&str], skip: &[String]) -> Option<ModFile> {
    let top = *parts.first()?;
    if top.starts_with('.') || skip.iter().any(|s| s == top) {
        return None;
    }
    match parts {
        [name] => {
            name.ends_with(".json").then(|| ModFile { mod_name: String::new(), name: name.to_string(), json: true })
        }
        [m, name] => {
            name.ends_with(".json").then(|| ModFile { mod_name: m.to_string(), name: name.to_string(), json: true })
        }
        [m, "files", rest @ ..] if !rest.is_empty() && !rest[rest.len() - 1].starts_with('.') => {
            Some(ModFile { mod_name: m.to_string(), name: format!("files/{}", rest.join("/")), json: false })
        }
        _ => None,
    }
}

fn walk(dir: &Path, rel: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    for name in sorted_names(dir) {
        let path = dir.join(&name);
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        rel.push(name);
        if meta.is_dir() {
            walk(&path, rel, out);
        } else if meta.is_file() {
            out.push(rel.clone());
        }
        rel.pop();
    }
}

fn export_mod_data(p: &Paths, rules: &Value, tree: &mut Tree) -> Vec<String> {
    let skip = strings(rules.get("mod_data_skip"));
    let root = p.mod_data();
    let mut found = Vec::new();
    walk(&root, &mut Vec::new(), &mut found);
    let mut out = Vec::new();
    for parts in found {
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let Some(f) = mod_file(&parts, &skip) else { continue };
        let path = parts.iter().fold(root.clone(), |d, x| d.join(x));
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let data = if f.json {
            let Some(mut obj) = parse(&bytes) else {
                log::warn!("settings sync: {} is not valid JSON: skipped", path.display());
                continue;
            };
            if let Some(m) = obj.as_object_mut() {
                for k in local_keys(rules, &f.mod_name, &f.name) {
                    m.remove(&k);
                }
            }
            json::repo(&obj)
        } else {
            bytes
        };
        if put_tree(tree, f.rel(), data) {
            out.push(f.rel());
        }
    }
    out
}

fn import_mod_data(p: &Paths, rules: &Value, tree: &Tree, write: bool) -> Vec<String> {
    let skip = strings(rules.get("mod_data_skip"));
    let mut out = Vec::new();
    for (rel, data) in tree.range("mod-data/".to_string()..).take_while(|(k, _)| k.starts_with("mod-data/")) {
        let parts: Vec<&str> = rel.split('/').skip(1).collect();
        let Some(f) = mod_file(&parts, &skip) else { continue };
        let dst = parts.iter().fold(p.mod_data(), |d, x| d.join(x));
        if !f.json {
            if put(&dst, data, write) {
                out.push(rel.clone());
            }
            continue;
        }
        let Some(mut obj) = parse(data) else { continue };
        let live = read_json(&dst);
        if let Some(m) = obj.as_object_mut() {
            for k in local_keys(rules, &f.mod_name, &f.name) {
                m.remove(&k);
                if let Some(v) = live.as_ref().and_then(|l| l.as_object()).and_then(|l| l.get(&k)) {
                    m.insert(k, v.clone());
                }
            }
        }
        if live.as_ref() != Some(&obj) {
            if write {
                put(&dst, &json::live(&obj), true);
            }
            out.push(rel.clone());
        }
    }
    out
}

// config.json: the allowlisted fields only.

fn is_pack(p: &Paths, rules: &Value, name: &str, packs: &BTreeSet<String>) -> bool {
    if packs.contains(name) || matches(name, &strings(rules.get("pack_patterns"))) {
        return true;
    }
    let dir = p.mods.join(name);
    dir.is_dir() && !dir.join("mod.toml").is_file()
}

fn name_of(m: &Value) -> &str {
    m.get("name").and_then(Value::as_str).unwrap_or_default()
}

/// The game options without the ids that stay on the machine (in `global` and under each of `characters`).
fn strip_game(game: &Value, ids: &[String]) -> Value {
    let mut g = game.clone();
    let strip = |values: Option<&mut Value>| {
        if let Some(m) = values.and_then(Value::as_object_mut) {
            ids.iter().for_each(|i| {
                m.remove(i);
            });
        }
    };
    strip(g.get_mut("global"));
    for values in g.get_mut("characters").and_then(Value::as_object_mut).into_iter().flat_map(|c| c.values_mut()) {
        strip(Some(values));
    }
    g
}

/// What this machine's config.json gives the repo's config.shared.json.
fn shared_config(p: &Paths, rules: &Value, tree: &Tree) -> Value {
    let cfg = p.cfg();
    let packs = pack_names(tree);
    let old = tree.get(SHARED_CONFIG).and_then(|b| parse(b)).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let in_old = |n: &str| old.get("mods").and_then(Value::as_array).is_some_and(|l| l.iter().any(|m| name_of(m) == n));
    let mut out = Map::new();
    for f in strings(rules.get("config_shared")) {
        let Some(mine) = cfg.get(&f) else {
            if let Some(v) = old.get(&f) {
                out.insert(f, v.clone());
            }
            continue;
        };
        let v = match f.as_str() {
            "game" => strip_game(mine, &strings(rules.get("game_local_ids"))),
            "mods" => {
                let mut list: Vec<Value> = mine
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| !is_pack(p, rules, name_of(m), &packs))
                    .filter(|m| !(p.fresh_mods.contains(name_of(m)) && in_old(name_of(m))))
                    .cloned()
                    .collect();
                let mut names: Vec<String> = list.iter().map(|m| name_of(m).to_string()).collect();
                // An entry this machine's config.json lacks keeps the repo's: the client drops entries without a
                // folder, a mod installed since the client last ran has none yet, and one installed since the last
                // sync was taken out above. None of these may switch the mod off everywhere; switching off travels
                // as "enabled": false, which the client writes for every installed mod. It goes back after the
                // entry it followed in the repo. (tools/sync.py's rule since the workspace's 0acb047.)
                let mut prev: Option<String> = None;
                for m in old.get("mods").and_then(Value::as_array).into_iter().flatten() {
                    let n = name_of(m).to_string();
                    if !names.contains(&n) && !is_pack(p, rules, &n, &packs) {
                        let at = prev.as_ref().and_then(|x| names.iter().position(|y| y == x)).map_or(0, |i| i + 1);
                        list.insert(at, m.clone());
                        names.insert(at, n.clone());
                    }
                    prev = Some(n);
                }
                Value::Array(list)
            }
            _ => mine.clone(),
        };
        out.insert(f, v);
    }
    Value::Object(out)
}

fn export_config(p: &Paths, rules: &Value, tree: &mut Tree) -> Vec<String> {
    if !p.config.is_file() {
        return Vec::new();
    }
    let data = json::repo(&shared_config(p, rules, tree));
    if put_tree(tree, SHARED_CONFIG.to_string(), data) { vec![SHARED_CONFIG.to_string()] } else { Vec::new() }
}

fn import_config(p: &Paths, rules: &Value, tree: &Tree, write: bool) -> Vec<String> {
    let Some(shared) = tree.get(SHARED_CONFIG).and_then(|b| parse(b)).and_then(|v| v.as_object().cloned()) else {
        return Vec::new();
    };
    let cfg = p.cfg();
    let mut new = cfg.clone();
    let packs = pack_names(tree);
    for f in strings(rules.get("config_shared")) {
        let Some(theirs) = shared.get(&f) else { continue };
        match f.as_str() {
            "game" => {
                let ids = strings(rules.get("game_local_ids"));
                let mut g = strip_game(theirs, &ids).as_object().cloned().unwrap_or_default();
                let object = |v: Option<&Value>| v.and_then(Value::as_object).cloned().unwrap_or_default();
                let (mut global, mut characters) = (object(g.get("global")), object(g.get("characters")));
                let mine = cfg.get(&f);
                let mine_global = object(mine.and_then(|m| m.get("global")));
                for i in &ids {
                    if let Some(v) = mine_global.get(i) {
                        global.insert(i.clone(), v.clone());
                    }
                }
                for (name, values) in object(mine.and_then(|m| m.get("characters"))) {
                    let entry = characters.entry(name).or_insert_with(|| values.clone());
                    for i in &ids {
                        if let (Some(v), Some(e)) = (values.get(i), entry.as_object_mut()) {
                            e.insert(i.clone(), v.clone());
                        }
                    }
                }
                g.insert("global".into(), Value::Object(global));
                g.insert("characters".into(), Value::Object(characters));
                new.insert(f, Value::Object(g));
            }
            "mods" => {
                let mine: Vec<Value> = cfg.get(&f).and_then(Value::as_array).cloned().unwrap_or_default();
                let here: Vec<Value> = theirs
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| p.mods.join(name_of(m)).is_dir())
                    .cloned()
                    .collect();
                let (packs_here, lua_here): (Vec<Value>, Vec<Value>) =
                    mine.into_iter().partition(|m| is_pack(p, rules, name_of(m), &packs));
                if lua_here != here {
                    new.insert(f, Value::Array(here.into_iter().chain(packs_here).collect()));
                }
            }
            _ => {
                new.insert(f, theirs.clone());
            }
        }
    }
    if new == cfg {
        return Vec::new();
    }
    if write {
        put(&p.config, &json::live(&Value::Object(new)), true);
    }
    vec!["config.json".to_string()]
}

/// This machine's shared files put into `tree` (nothing is ever taken out of it: a file deleted here stays in the
/// repo). The repo paths that changed.
pub fn export(p: &Paths, tree: &mut Tree) -> anyhow::Result<Vec<String>> {
    let rules = load_rules(tree)?;
    let mut out = export_user(p, &rules, tree);
    out.extend(export_mod_data(p, &rules, tree));
    out.extend(export_config(p, &rules, tree));
    Ok(out)
}

/// The tree's files put into the live folders, the keys and fields that stay on the machine kept. What changed
/// (with `write` off, what would).
pub fn import(p: &Paths, tree: &Tree, write: bool) -> anyhow::Result<Vec<String>> {
    let rules = load_rules(tree)?;
    let mut out = import_user(p, &rules, tree, write);
    out.extend(import_mod_data(p, &rules, tree, write));
    out.extend(import_config(p, &rules, tree, write));
    Ok(out)
}

/// The live file a repo path is exported from and imported to: a character's file under USER, or a file under
/// mod-data. None for anything else (the shared config is part of config.json, never a file to remove).
pub fn live_path(p: &Paths, repo_path: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = repo_path.split('/').collect();
    if parts.iter().any(|x| x.is_empty() || *x == "." || *x == "..") {
        return None;
    }
    match parts[..] {
        ["USER", cid, name] if hex_name(cid) => Some(p.user.as_ref()?.join(cid).join(name)),
        ["mod-data", _, ..] => Some(parts[1..].iter().fold(p.mod_data(), |d, x| d.join(x))),
        _ => None,
    }
}

/// The Lua mods installed here: the folders of the mods folder that hold a mod.toml.
pub fn installed_mods(p: &Paths) -> BTreeSet<String> {
    sorted_names(&p.mods).into_iter().filter(|n| p.mods.join(n).join("mod.toml").is_file()).collect()
}

/// The Lua mods switched on in the repo's list that this machine has no folder for.
pub fn missing_mods(p: &Paths, tree: &Tree) -> Vec<String> {
    let (Ok(rules), packs) = (load_rules(tree), pack_names(tree)) else { return Vec::new() };
    let shared = tree.get(SHARED_CONFIG).and_then(|b| parse(b));
    shared
        .as_ref()
        .and_then(|s| s.get("mods"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| m.get("enabled").and_then(Value::as_bool).unwrap_or(false))
        .map(|m| name_of(m).to_string())
        .filter(|n| !is_pack(p, &rules, n, &packs) && !p.mods.join(n).is_dir())
        .collect()
}

/// A copy of every live file an import may replace, in `<data>/<name>/`.
pub fn backup(p: &Paths, tree: &Tree, name: &str) -> anyhow::Result<PathBuf> {
    let rules = load_rules(tree)?;
    let dst = p.data.join(name);
    std::fs::create_dir_all(&dst)?;
    if p.config.is_file() {
        std::fs::copy(&p.config, dst.join("config.json"))?;
    }
    let mut found = Vec::new();
    walk(&p.mod_data(), &mut Vec::new(), &mut found);
    for parts in found {
        let (from, to) = parts.iter().fold((p.mod_data(), dst.join("mod-data")), |(a, b), x| (a.join(x), b.join(x)));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::copy(from, to)?;
    }
    let mut mine = Tree::new();
    export_user(p, &rules, &mut mine);
    for (rel, data) in mine {
        let to = rel.split('/').fold(dst.clone(), |d, x| d.join(x));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(to, data)?;
    }
    Ok(dst)
}
