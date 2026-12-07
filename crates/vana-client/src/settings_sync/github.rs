//! The settings repo on GitHub, through its REST API: no git on the machine. A read is the branch's ref and, when
//! it has moved, the commit's files as one zip; a write is the changed files as blobs, a tree on the parent's,
//! a commit, and the ref moved forward without force, which GitHub refuses when another machine pushed first.

use super::{Remote, Tree};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::Read;
use std::time::{Duration, Instant};

pub struct GitHub {
    /// `https://api.github.com` (another for the tests).
    api: String,
    /// `owner/name`.
    repo: String,
    branch: String,
    /// A token that may read and write the repo's contents.
    token: String,
    /// The commit whose files this machine already holds (its last sync's), so an unmoved branch costs one request.
    known: Option<(String, Tree)>,
    /// When the whole of the work has to be over (a sync at launch must not hold the start up): each request gets
    /// what is left, and none is made with nothing left.
    deadline: Option<Instant>,
}

impl GitHub {
    pub fn new(repo: &str, branch: &str, token: &str, known: Option<(String, Tree)>) -> Self {
        Self::at("https://api.github.com", repo, branch, token, known)
    }

    fn at(api: &str, repo: &str, branch: &str, token: &str, known: Option<(String, Tree)>) -> Self {
        GitHub { api: api.into(), repo: repo.into(), branch: branch.into(), token: token.into(), known, deadline: None }
    }

    /// With every request over by `deadline`.
    pub fn until(mut self, deadline: Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// One request under the repo: the status and the body. The token goes to the API's host only (a redirect to
    /// the zip's own host carries GitHub's short-lived one in its address).
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<(u16, Vec<u8>)> {
        let left = match self.deadline.map(|d| d.saturating_duration_since(Instant::now())) {
            Some(left) if left < Duration::from_millis(300) => bail!("{method} {path}: out of time"),
            Some(left) => left.min(Duration::from_secs(30)),
            None => Duration::from_secs(30),
        };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .user_agent(concat!("vana-client/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(left))
            .http_status_as_error(false)
            .build()
            .into();
        let url = format!("{}/repos/{}/{path}", self.api, self.repo);
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {}", self.token));
        let resp = match body {
            Some(b) => agent.run(req.header("Content-Type", "application/json").body(serde_json::to_vec(b)?)?),
            None => agent.run(req.body(())?),
        };
        let mut resp = resp.with_context(|| format!("{method} {path}"))?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().with_config().limit(256 << 20).read_to_vec()?;
        Ok((status, body))
    }

    /// A request that must succeed: its JSON.
    fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let (status, bytes) = self.call(method, path, body)?;
        if !(200..300).contains(&status) {
            bail!("{method} {path}: {}", refusal(status, &bytes));
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// GitHub's words for a refusal, with what they usually mean for a token.
fn refusal(status: u16, body: &[u8]) -> String {
    let said = serde_json::from_slice::<Value>(body).ok().and_then(|v| v["message"].as_str().map(str::to_string));
    let hint = match status {
        401 => " (the token is wrong or has expired)",
        403 | 404 => " (the token may not reach this repo, or not write its contents)",
        _ => "",
    };
    format!("GitHub answered {status}{}{hint}", said.map(|s| format!(": {s}")).unwrap_or_default())
}

fn sha(v: &Value, what: &str) -> Result<String> {
    v["sha"].as_str().map(str::to_string).with_context(|| format!("GitHub's {what} has no sha"))
}

/// A commit's files from GitHub's zip of it: everything under the one folder the zip holds.
fn unzip(bytes: Vec<u8>) -> Result<Tree> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("GitHub's zip of the repo")?;
    let mut tree = Tree::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name()?.to_string();
        let Some((_, rel)) = name.split_once('/') else { continue };
        let rel = rel.to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        tree.insert(rel, data);
    }
    Ok(tree)
}

fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for (k, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if k <= c.len() { ABC[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    out
}

impl Remote for GitHub {
    fn head(&mut self) -> Result<Option<(String, Tree)>> {
        let path = format!("git/ref/heads/{}", self.branch);
        let (status, bytes) = self.call("GET", &path, None)?;
        // A repo without commits answers 409 ("Git Repository is empty"); one without the branch 404, which is
        // also what a token that cannot see the repo gets, so that is not taken for an empty repo.
        if status == 409 {
            return Ok(None);
        }
        if status != 200 {
            bail!("the settings repo's branch {}: {}", self.branch, refusal(status, &bytes));
        }
        let commit = sha(&serde_json::from_slice::<Value>(&bytes)?["object"], "ref")?;
        if let Some((known, tree)) = &self.known
            && *known == commit
        {
            return Ok(Some((commit, tree.clone())));
        }
        let (status, bytes) = self.call("GET", &format!("zipball/{commit}"), None)?;
        if status != 200 {
            bail!("the settings repo's files: {}", refusal(status, &bytes));
        }
        let tree = unzip(bytes)?;
        self.known = Some((commit.clone(), tree.clone()));
        Ok(Some((commit, tree)))
    }

    fn push(&mut self, parent: &str, old: &Tree, new: &Tree, message: &str) -> Result<Option<String>> {
        let base = sha(&self.json("GET", &format!("git/commits/{parent}"), None)?["tree"], "commit's tree")?;
        let mut entries = Vec::new();
        for (path, data) in new.iter().filter(|(k, v)| old.get(*k) != Some(*v)) {
            // Text goes in the tree's own request; anything else (a macro file) as a blob of its own first.
            let mut entry = json!({"path": path, "mode": "100644", "type": "blob"});
            match std::str::from_utf8(data) {
                Ok(text) => entry["content"] = json!(text),
                Err(_) => {
                    let blob = json!({"content": base64(data), "encoding": "base64"});
                    entry["sha"] = json!(sha(&self.json("POST", "git/blobs", Some(&blob))?, "blob")?);
                }
            }
            entries.push(entry);
        }
        for path in old.keys().filter(|k| !new.contains_key(*k)) {
            entries.push(json!({"path": path, "mode": "100644", "type": "blob", "sha": null}));
        }
        let tree = sha(&self.json("POST", "git/trees", Some(&json!({"base_tree": base, "tree": entries})))?, "tree")?;
        let commit = json!({"message": message, "tree": tree, "parents": [parent]});
        let commit = sha(&self.json("POST", "git/commits", Some(&commit))?, "commit")?;
        // Forward only: GitHub answers 422 when the branch is no longer at `parent`.
        let moved = json!({"sha": commit, "force": false});
        let (status, bytes) = self.call("PATCH", &format!("git/refs/heads/{}", self.branch), Some(&moved))?;
        match status {
            200 => {
                self.known = Some((commit.clone(), new.clone()));
                Ok(Some(commit))
            }
            422 => Ok(None),
            _ => bail!("moving the settings repo's branch: {}", refusal(status, &bytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// What a stand-in for GitHub's API holds: commits (their tree's name and parent), trees, blobs and the branch.
    #[derive(Default)]
    struct Store {
        commits: HashMap<String, (String, Option<String>)>,
        trees: HashMap<String, Tree>,
        blobs: HashMap<String, Vec<u8>>,
        branch: Option<String>,
        n: u32,
        /// Requests seen, as "METHOD path".
        seen: Vec<String>,
        /// A commit another machine makes just before the next move of the branch.
        race: Option<Tree>,
    }

    impl Store {
        fn name(&mut self, kind: &str) -> String {
            self.n += 1;
            format!("{kind}{}", self.n)
        }

        fn commit(&mut self, tree: Tree) -> String {
            let (t, c) = (self.name("t"), self.name("c"));
            self.trees.insert(t.clone(), tree);
            self.commits.insert(c.clone(), (t, self.branch.clone()));
            self.branch = Some(c.clone());
            c
        }

        fn head_tree(&self) -> &Tree {
            &self.trees[&self.commits[self.branch.as_ref().unwrap()].0]
        }
    }

    fn unbase64(s: &str) -> Vec<u8> {
        let val = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        let mut out = Vec::new();
        for q in s.as_bytes().chunks(4) {
            let n = q.iter().fold(0u32, |n, &c| n << 6 | if c == b'=' { 0 } else { u32::from(val(c)) });
            let pad = q.iter().filter(|&&c| c == b'=').count();
            out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
        }
        out
    }

    fn answer(store: &mut Store, method: &str, path: &str, auth: &str, body: &[u8]) -> (u16, Vec<u8>) {
        store.seen.push(format!("{method} {path}"));
        let say = |status: u16, v: Value| (status, serde_json::to_vec(&v).unwrap());
        if auth != "Bearer good" {
            return say(401, json!({"message": "Bad credentials"}));
        }
        let Some(rest) = path.strip_prefix("/repos/me/settings/") else {
            return say(404, json!({"message": "Not Found"}));
        };
        let body: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        match (method, rest) {
            ("GET", "git/ref/heads/main") => match &store.branch {
                Some(c) => say(200, json!({"object": {"sha": c}})),
                None => say(409, json!({"message": "Git Repository is empty."})),
            },
            ("GET", r) if r.starts_with("zipball/") => {
                let tree = &store.trees[&store.commits[&r[8..]].0];
                let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
                let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
                zip.add_directory("me-settings-abc/", plain).unwrap();
                for (path, data) in tree {
                    zip.start_file(format!("me-settings-abc/{path}"), plain).unwrap();
                    zip.write_all(data).unwrap();
                }
                (200, zip.finish().unwrap().into_inner())
            }
            ("GET", r) if r.starts_with("git/commits/") => match store.commits.get(&r[12..]) {
                Some((t, _)) => say(200, json!({"tree": {"sha": t}})),
                None => say(404, json!({"message": "Not Found"})),
            },
            ("POST", "git/blobs") => {
                assert_eq!(body["encoding"], "base64");
                let name = store.name("b");
                store.blobs.insert(name.clone(), unbase64(body["content"].as_str().unwrap()));
                say(201, json!({"sha": name}))
            }
            ("POST", "git/trees") => {
                let mut tree = store.trees[body["base_tree"].as_str().unwrap()].clone();
                for e in body["tree"].as_array().unwrap() {
                    let path = e["path"].as_str().unwrap().to_string();
                    assert_eq!((e["mode"].as_str(), e["type"].as_str()), (Some("100644"), Some("blob")));
                    match (e.get("content"), e.get("sha")) {
                        (Some(text), _) => tree.insert(path, text.as_str().unwrap().as_bytes().to_vec()),
                        (None, Some(Value::Null)) => tree.remove(&path),
                        (None, Some(s)) => tree.insert(path, store.blobs[s.as_str().unwrap()].clone()),
                        _ => panic!("a tree entry with neither content nor sha"),
                    };
                }
                let name = store.name("t");
                store.trees.insert(name.clone(), tree);
                say(201, json!({"sha": name}))
            }
            ("POST", "git/commits") => {
                let name = store.name("c");
                let parent = body["parents"][0].as_str().map(str::to_string);
                store.commits.insert(name.clone(), (body["tree"].as_str().unwrap().to_string(), parent));
                say(201, json!({"sha": name}))
            }
            ("PATCH", "git/refs/heads/main") => {
                if let Some(t) = store.race.take() {
                    store.commit(t);
                }
                assert_eq!(body["force"], false);
                let to = body["sha"].as_str().unwrap().to_string();
                if store.commits[&to].1 != store.branch {
                    return say(422, json!({"message": "Update is not a fast forward"}));
                }
                store.branch = Some(to.clone());
                say(200, json!({"object": {"sha": to}}))
            }
            _ => say(404, json!({"message": "Not Found"})),
        }
    }

    /// The stand-in served on a local port: its address and its store.
    fn serve() -> (String, Arc<Mutex<Store>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let store = Arc::new(Mutex::new(Store::default()));
        let shared = store.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let (method, path) = (parts.next().unwrap().to_string(), parts.next().unwrap().to_string());
                let (mut length, mut auth) = (0usize, String::new());
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    let Some((k, v)) = h.trim_end().split_once(": ") else { break };
                    match k.to_ascii_lowercase().as_str() {
                        "content-length" => length = v.parse().unwrap(),
                        "authorization" => auth = v.to_string(),
                        _ => {}
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let (status, out) = answer(&mut shared.lock().unwrap(), &method, &path, &auth, &body);
                let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
                let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&out));
            }
        });
        (api, store)
    }

    fn tree(files: &[(&str, &[u8])]) -> Tree {
        files.iter().map(|(k, v)| (k.to_string(), v.to_vec())).collect()
    }

    #[test]
    fn reads_the_branch_and_writes_a_commit_on_it() {
        let (api, store) = serve();
        let mut hub = GitHub::at(&api, "me/settings", "main", "good", None);
        // No commits yet.
        assert!(hub.head().unwrap().is_none());
        let first = tree(&[
            ("sync.json", b"{}\n"),
            ("USER/1a/mcr.dat", &[0, 159, 146, 150, 255]),
            ("mod-data/a.json", b"{\n  \"k\": 1\n}\n"),
        ]);
        let c1 = store.lock().unwrap().commit(first.clone());
        let (head, files) = hub.head().unwrap().unwrap();
        assert_eq!((&head, &files), (&c1, &first));
        // Asked again with the branch where it was: the ref alone, no second download.
        store.lock().unwrap().seen.clear();
        assert_eq!(hub.head().unwrap().unwrap().0, c1);
        assert_eq!(store.lock().unwrap().seen, ["GET /repos/me/settings/git/ref/heads/main"]);
        // A text file changed, a binary one added, one removed.
        let mut next = first.clone();
        next.insert("mod-data/a.json".into(), "{\n  \"k\": \"é\"\n}\n".into());
        next.insert("USER/1a/es0.dat".into(), vec![255, 0, 1, 2, 254, 253, 7]);
        next.remove("USER/1a/mcr.dat");
        let c2 = hub.push(&c1, &first, &next, "sync from phone: 3 file(s)").unwrap().unwrap();
        let s = store.lock().unwrap();
        assert_eq!((s.branch.as_ref(), s.head_tree()), (Some(&c2), &next));
        // One blob (the binary file); the text went with the tree.
        assert_eq!(s.blobs.len(), 1);
    }

    #[test]
    fn a_push_onto_a_branch_that_moved_is_refused_and_writes_nothing_to_it() {
        let (api, store) = serve();
        let first = tree(&[("sync.json", b"{}\n")]);
        let c1 = store.lock().unwrap().commit(first.clone());
        let mut hub = GitHub::at(&api, "me/settings", "main", "good", None);
        let mine = tree(&[("sync.json", b"{}\n"), ("a.json", b"1\n")]);
        let theirs = tree(&[("sync.json", b"{}\n"), ("b.json", b"2\n")]);
        store.lock().unwrap().race = Some(theirs.clone());
        assert!(hub.push(&c1, &first, &mine, "m").unwrap().is_none());
        assert_eq!(store.lock().unwrap().head_tree(), &theirs);
        // The next read sees the other machine's commit.
        assert_eq!(hub.head().unwrap().unwrap().1, theirs);
    }

    #[test]
    fn a_bad_token_is_an_error_that_says_so() {
        let (api, store) = serve();
        store.lock().unwrap().commit(tree(&[("sync.json", b"{}\n")]));
        let e = GitHub::at(&api, "me/settings", "main", "bad", None).head().unwrap_err();
        assert!(format!("{e:#}").contains("401") && format!("{e:#}").contains("token"), "{e:#}");
    }

    #[test]
    fn a_whole_sync_through_the_api() {
        // The engine's own tests use a repo in memory; this is one pass of it over HTTP.
        let (api, store) = serve();
        let rules = br#"{"user_files": ["mcr*.dat"], "config_shared": ["language"]}"#;
        store.lock().unwrap().commit(tree(&[("sync.json", rules), ("USER/1a/mcr.dat", b"desk")]));
        let root = std::env::temp_dir().join(format!("vana-settings-sync-hub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let user = root.join("game/FINAL FANTASY XI/USER");
        std::fs::create_dir_all(user.join("2b")).unwrap();
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(user.join("2b/mcr.dat"), [1, 2, 255]).unwrap();
        std::fs::write(root.join("data/config.json"), br#"{"language": "ja"}"#).unwrap();
        let p = super::super::Paths {
            config: root.join("data/config.json"),
            data: root.join("data"),
            mods: root.join("data/mods"),
            user: Some(user.clone()),
            fresh_mods: Default::default(),
        };
        let mut hub = GitHub::at(&api, "me/settings", "main", "good", None);
        let r = super::super::sync(&p, &mut hub, &root.join("state"), "phone", "1").unwrap();
        assert!(r.first && r.sent == ["USER/2b/mcr.dat", "config.shared.json"], "{r:?}");
        assert_eq!(std::fs::read(user.join("1a/mcr.dat")).unwrap(), b"desk");
        let s = store.lock().unwrap();
        assert_eq!(s.head_tree()["USER/2b/mcr.dat"], [1, 2, 255]);
        assert_eq!(s.head_tree()["config.shared.json"], b"{\n  \"language\": \"ja\"\n}\n");
        drop(s);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn base64_is_the_standard_one() {
        for (data, want) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE=")]
        {
            assert_eq!(base64(data.as_bytes()), want);
            assert_eq!(unbase64(want), data.as_bytes());
        }
    }

    /// Against the real repo, read only (not run by default): VANA_SYNC_TOKEN, VANA_SYNC_GITHUB (`owner/name`)
    /// and VANA_SYNC_OUT, where the branch's files are written for a `diff -r` with a checkout.
    #[test]
    #[ignore]
    fn real_head() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
        let mut hub = GitHub::new(&var("VANA_SYNC_GITHUB"), "main", &var("VANA_SYNC_TOKEN"), None);
        let (commit, files) = hub.head().unwrap().unwrap();
        println!("head {commit}: {} files", files.len());
        super::super::save_state(std::path::Path::new(&var("VANA_SYNC_OUT")), &commit, &files).unwrap();
    }
}
