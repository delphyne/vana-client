//! Mods for a machine that cannot run git or a mod's install (a phone): the settings repo's `mods.json` names, for
//! each mod that is a checkout on some desktop, its public GitHub repo and a commit (`tools/sync.py` in the
//! workspace keeps it), and that commit's zip is the mod.
//!
//! A download is staged beside the mods folder and put in place at a start, before anything reads the mods: a
//! folder is never changed under a client that has loaded it.

use super::Tree;
use anyhow::{Context, Result, bail};
use std::io::Read;
use std::path::Path;

/// The file in an installed mod's folder that holds the commit it was made from.
pub const MARK: &str = ".vana-pin";

/// A repo's folders that are not the mod (as `tools/ios_sync.py` leaves them out of a copy by cable).
const SKIP_DIRS: [&str; 7] = [".git", ".github", ".venv", "__pycache__", "node_modules", "handoffs", "target"];

#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    /// The mod's folder name.
    pub name: String,
    /// `owner/name` on GitHub.
    pub repo: String,
    pub commit: String,
    /// The mod's folder inside the repo ("" for the repo itself).
    pub path: String,
}

impl Pin {
    pub fn url(&self) -> String {
        format!("https://codeload.github.com/{}/zip/{}", self.repo, self.commit)
    }
}

fn plain(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// The repo's `mods.json`, the entries that are well formed (a name that is one plain folder name, a repo of two
/// such parts, a commit's full hex name, a path without `..`): anything else could write outside the mods folder
/// or fetch from somewhere else.
pub fn manifest(tree: &Tree) -> Vec<Pin> {
    let v: serde_json::Value = tree.get("mods.json").and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default();
    let text = |m: &serde_json::Value, k: &str| m.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    v["mods"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| Pin { name: text(m, "name"), repo: text(m, "repo"), commit: text(m, "commit"), path: text(m, "path") })
        .filter(|p| {
            plain(&p.name)
                && p.repo.split('/').count() == 2
                && p.repo.split('/').all(plain)
                && p.commit.len() == 40
                && p.commit.chars().all(|c| c.is_ascii_hexdigit())
                && p.path.split('/').all(|x| x.is_empty() || plain(x))
        })
        .collect()
}

/// The pins this machine has not got: no folder in `mods`, or one made from another commit (or by hand).
pub fn wanted(pins: &[Pin], mods: &Path) -> Vec<Pin> {
    let has = |p: &Pin| std::fs::read_to_string(mods.join(&p.name).join(MARK)).is_ok_and(|c| c.trim() == p.commit);
    pins.iter().filter(|p| !has(p)).cloned().collect()
}

/// A commit's zip from GitHub unpacked as the mod `pin` into `dest` (made anew): the files under the zip's one
/// folder and the pin's path, without the repo's development folders, and the mark. Not a mod without a mod.toml.
pub fn unpack(zip: Vec<u8>, pin: &Pin, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip)).context("the mod's zip")?;
    let _ = std::fs::remove_dir_all(dest);
    let under: Vec<&str> = pin.path.split('/').filter(|x| !x.is_empty()).collect();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name()?.to_string();
        // The first part is GitHub's folder for the commit; then the pin's path; the rest is the file in the mod.
        let parts: Vec<&str> = name.split('/').skip(1).collect();
        let Some(rel) = parts.strip_prefix(&under[..]).filter(|r| !r.is_empty()) else { continue };
        if rel.iter().any(|x| x.is_empty() || *x == "." || *x == ".." || x.contains('\\'))
            || rel[..rel.len() - 1].iter().any(|d| SKIP_DIRS.contains(d))
            || rel[rel.len() - 1] == ".DS_Store"
        {
            continue;
        }
        let path = rel.iter().fold(dest.to_path_buf(), |d, x| d.join(x));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        std::fs::write(path, data)?;
    }
    if !dest.join("mod.toml").is_file() {
        let _ = std::fs::remove_dir_all(dest);
        bail!(
            "{} at {} has no mod.toml{}",
            pin.repo,
            &pin.commit[..8],
            if under.is_empty() { "" } else { " under its path" }
        );
    }
    std::fs::write(dest.join(MARK), &pin.commit)?;
    Ok(())
}

/// A commit's zip, downloaded without signing in (the mods' repos are public).
pub fn download(pin: &Pin) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("vana-client/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent.get(pin.url()).call().with_context(|| pin.url())?;
    match resp.status().as_u16() {
        200 => Ok(resp.body_mut().with_config().limit(1 << 30).read_to_vec()?),
        401 | 403 | 404 => bail!("{} is not public, or has no commit {}", pin.repo, &pin.commit[..8]),
        other => bail!("{}: GitHub answered {other}", pin.url()),
    }
}

/// Each wanted pin downloaded into `staged/<name>` (`fetch`: the zip for a pin). The names staged, and a line for
/// each that failed (the others go on).
pub fn stage(pins: &[Pin], staged: &Path, fetch: impl Fn(&Pin) -> Result<Vec<u8>>) -> (Vec<String>, Vec<String>) {
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for pin in pins {
        // Already staged at this commit by an earlier run.
        if !wanted(std::slice::from_ref(pin), staged).is_empty()
            && let Err(e) = fetch(pin).and_then(|zip| unpack(zip, pin, &staged.join(&pin.name)))
        {
            failed.push(format!("{}: {e:#}", pin.name));
            continue;
        }
        done.push(pin.name.clone());
    }
    (done, failed)
}

/// Every staged mod put in the mods folder in place of what was there. Only before the mods are read (a start),
/// or when the client is about to close. The names put in place.
pub fn apply(staged: &Path, mods: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(staged)
        .map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names.retain(|name| {
        let (from, to) = (staged.join(name), mods.join(name));
        if !plain(name) || !from.join(MARK).is_file() {
            return false;
        }
        let _ = std::fs::create_dir_all(mods);
        // A link (a development checkout on a desktop) is taken away as a link; a folder with its files.
        let _ = std::fs::remove_file(&to).or_else(|_| std::fs::remove_dir_all(&to));
        match std::fs::rename(&from, &to) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("mod {name}: not put in place: {e}");
                false
            }
        }
    });
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.add_directory("me-foo-abc123/", plain).unwrap();
        for (path, data) in files {
            zip.start_file(format!("me-foo-abc123/{path}"), plain).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vana-settings-mods-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn pin(name: &str, commit: char, path: &str) -> Pin {
        Pin { name: name.into(), repo: "me/foo".into(), commit: commit.to_string().repeat(40), path: path.into() }
    }

    #[test]
    fn the_manifest_keeps_only_entries_that_stay_in_the_mods_folder() {
        let c = "a".repeat(40);
        let json = serde_json::json!({"mods": [
            {"name": "foo", "repo": "me/foo", "commit": c},
            {"name": "bar", "repo": "me/mono", "commit": c, "path": "mods/bar"},
            {"name": "../evil", "repo": "me/foo", "commit": c},
            {"name": ".hidden", "repo": "me/foo", "commit": c},
            {"name": "x", "repo": "me/foo/../../other", "commit": c},
            {"name": "y", "repo": "me/foo", "commit": "main"},
            {"name": "z", "repo": "me/foo", "commit": c, "path": "../up"},
            {"repo": "me/foo", "commit": c},
        ]});
        let tree = Tree::from([("mods.json".to_string(), serde_json::to_vec(&json).unwrap())]);
        let names: Vec<String> = manifest(&tree).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["foo", "bar"]);
        assert!(manifest(&Tree::new()).is_empty());
    }

    #[test]
    fn a_commits_zip_becomes_the_mod_staged_then_in_place() {
        let root = scratch("install");
        let (staged, mods) = (root.join("staged"), root.join("mods"));
        // Installed by hand before (no mark), with a file the mod has since dropped.
        std::fs::create_dir_all(mods.join("foo")).unwrap();
        std::fs::write(mods.join("foo/old.lua"), "old").unwrap();
        let p = pin("foo", 'a', "");
        assert_eq!(wanted(std::slice::from_ref(&p), &mods), [p.clone()]);
        let zip = zip_of(&[
            ("mod.toml", "name = 'foo'"),
            ("init.lua", "-- new"),
            ("lib/a.lua", "a"),
            (".github/workflows/x.yml", "ci"),
            ("handoffs/notes.md", "notes"),
            ("tools/target/big.bin", "build output"),
            ("../escape.lua", "no"),
        ]);
        let (done, failed) = stage(std::slice::from_ref(&p), &staged, |_| Ok(zip.clone()));
        assert_eq!((done, failed), (vec!["foo".to_string()], Vec::new()));
        // Nothing in the mods folder has changed yet.
        assert!(mods.join("foo/old.lua").is_file() && !mods.join("foo/init.lua").exists());
        assert_eq!(apply(&staged, &mods), ["foo"]);
        let read = |f: &str| std::fs::read_to_string(mods.join("foo").join(f)).unwrap();
        assert_eq!((read("init.lua"), read("lib/a.lua"), read(MARK)), ("-- new".into(), "a".into(), "a".repeat(40)));
        for gone in ["old.lua", ".github", "handoffs", "tools/target"] {
            assert!(!mods.join("foo").join(gone).exists(), "{gone}");
        }
        assert!(!root.join("escape.lua").exists() && !staged.join("escape.lua").exists());
        // Got now; a moved pin is wanted again.
        assert!(wanted(std::slice::from_ref(&p), &mods).is_empty());
        assert_eq!(wanted(&[pin("foo", 'b', "")], &mods).len(), 1);
        assert!(apply(&staged, &mods).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The real thing (not run by default): every pin of the `mods.json` in VANA_SYNC_REPO/files downloaded from
    /// GitHub and unpacked under VANA_SYNC_OUT.
    #[test]
    #[ignore]
    fn real_download() {
        let var = |k: &str| std::path::PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set")));
        let json = std::fs::read(var("VANA_SYNC_REPO").join("files/mods.json")).unwrap();
        let pins = manifest(&Tree::from([("mods.json".to_string(), json)]));
        let (done, failed) = stage(&pins, &var("VANA_SYNC_OUT"), download);
        println!("staged {}: {done:?}\nfailed: {failed:#?}", done.len());
        assert!(failed.is_empty());
    }

    #[test]
    fn a_mod_in_a_folder_of_its_repo_and_a_zip_that_is_no_mod() {
        let root = scratch("sub");
        let zip = zip_of(&[
            ("README.md", "repo"),
            ("mods/bar/mod.toml", "x"),
            ("mods/bar/init.lua", "bar"),
            ("mods/other/mod.toml", "y"),
        ]);
        unpack(zip.clone(), &pin("bar", 'a', "mods/bar"), &root.join("bar")).unwrap();
        assert!(
            root.join("bar/init.lua").is_file()
                && !root.join("bar/README.md").exists()
                && !root.join("bar/mods").exists()
        );
        // The repo's top has no mod.toml: refused, and nothing is left behind.
        let e = unpack(zip, &pin("top", 'a', ""), &root.join("top")).unwrap_err();
        assert!(format!("{e:#}").contains("no mod.toml") && !root.join("top").exists());
        // A failed download is named and the others still go.
        let good = zip_of(&[("mod.toml", "x")]);
        let (done, failed) = stage(&[pin("a", 'a', ""), pin("b", 'a', "")], &root.join("staged"), |p| {
            if p.name == "a" { bail!("not public") } else { Ok(good.clone()) }
        });
        assert_eq!(done, ["b"]);
        assert!(failed.len() == 1 && failed[0].starts_with("a: not public"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
