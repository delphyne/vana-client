//! The settings sync on the device itself (iOS; not retail): macros, mod settings and game options through the
//! private settings repo on GitHub, with no Mac attached (`crate::settings_sync`; the desktops' is the workspace's
//! `tools/sync.py` around `make run`).
//!
//! - **At launch**, before the config is read: a whole sync, held to a few seconds so a poor network cannot hold
//!   the start up. This is the one time the live files may change, because nothing has read them yet.
//! - **On going to the background**: this device's changes are sent and nothing is taken (the client is still
//!   running, and files changed under it would be written over, and then sent back, by its next save).
//! - **From the login screen**: the setup (the repo, this device's name, a token) and a sync by hand, after which
//!   the app closes if anything changed here, for the same reason.

use crate::settings_sync::{self as engine, GitHub, Paths, Remote, Report, mods};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const BRANCH: &str = "main";
/// The most a sync at launch may take.
const LAUNCH_BUDGET: Duration = Duration::from_secs(8);

/// What the user set up: the repo (`owner/name`), this device's name in the commit messages, and the token.
#[derive(Clone)]
struct Setup {
    repo: String,
    name: String,
    token: String,
}

fn setup_file() -> PathBuf {
    crate::config::data_dir().join("sync-remote.json")
}

fn state_dir() -> PathBuf {
    crate::config::data_dir().join("sync-state")
}

/// Where a mod's download waits to be put in the mods folder (beside it, not in it: the client takes every folder
/// in there for a mod or a pack).
fn staged_dir() -> PathBuf {
    crate::config::data_dir().join("mods-staged")
}

/// The mods the repo's `mods.json` pins that this device has not got, downloaded and staged: the names staged
/// and a line for each that failed.
fn stage_mods(tree: &engine::Tree) -> (Vec<String>, Vec<String>) {
    let pins = mods::wanted(&mods::manifest(tree), &crate::config::mods_dir());
    mods::stage(&pins, &staged_dir(), mods::download)
}

/// The setup, its token opened with this device's key (as a saved login's password is).
fn load() -> Option<Setup> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(setup_file()).ok()?).ok()?;
    let (repo, name) = (v["repo"].as_str()?.to_string(), v["name"].as_str().unwrap_or("iPhone").to_string());
    let token = crate::secret::open_token("github.com", &repo, v["token"].as_str()?)?;
    Some(Setup { repo, name, token })
}

fn save(s: &Setup) -> anyhow::Result<()> {
    let sealed = crate::secret::seal_token("github.com", &s.repo, &s.token)?;
    let v = serde_json::json!({"repo": s.repo, "name": s.name, "token": sealed});
    std::fs::create_dir_all(crate::config::data_dir())?;
    std::fs::write(setup_file(), serde_json::to_vec_pretty(&v)?)?;
    Ok(())
}

fn paths() -> Paths {
    let data = crate::config::data_dir();
    Paths {
        config: crate::config::config_path(),
        mods: crate::config::mods_dir(),
        user: Some(data.join("game").join("FINAL FANTASY XI").join("USER")),
        fresh_mods: Default::default(),
        data,
    }
}

fn hub(s: &Setup, budget: Duration) -> GitHub {
    GitHub::new(&s.repo, BRANCH, &s.token, engine::known(&state_dir())).until(Instant::now() + budget)
}

fn whole(s: &Setup, budget: Duration) -> anyhow::Result<Report> {
    let stamp = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string();
    engine::sync(&paths(), &mut hub(s, budget), &state_dir(), &s.name, &stamp)
}

/// A sync's result in a few lines for the user, and whether any of it wants telling without being asked.
fn describe(r: &Report) -> (Vec<String>, bool) {
    let backup =
        r.backup.as_ref().and_then(|b| b.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let list = |v: &[String]| {
        let shown = v.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        if v.len() > 6 { format!("{shown} and {} more", v.len() - 6) } else { shown }
    };
    let mut lines = Vec::new();
    if r.first {
        lines.push(format!("First sync: this device took the repo's settings. Its own are kept in {backup}."));
    }
    lines.push(format!("{} file(s) sent, {} updated here.", r.sent.len(), r.updated.len()));
    if !r.removed.is_empty() {
        lines.push(format!("Removed here, as in the repo: {}", list(&r.removed)));
    }
    if !r.clashes.is_empty() {
        lines.push(format!(
            "Changed here and on another machine; the repo's kept, this device's saved in {backup}/repo: {}",
            list(&r.clashes)
        ));
    }
    if r.unsent {
        lines.push("This device's changes were not sent; the next sync sends them.".into());
    }
    if !r.missing_mods.is_empty() {
        lines.push(format!("Switched on elsewhere, not installed here: {}", list(&r.missing_mods)));
    }
    // Mods not installed here are no news after the first time (the window lists them when it is opened): a
    // window over the login screen at every start is in the way, and a controller cannot close it by a tap.
    (lines, r.first || !r.clashes.is_empty())
}

/// The launch sync's lines, whether they are to be shown unasked, and whether it failed.
static LAUNCH: Mutex<Option<(Vec<String>, bool, bool)>> = Mutex::new(None);
/// A send is under way (one at a time).
static SENDING: AtomicBool = AtomicBool::new(false);
/// A sync by hand changed files the running client has already read: nothing may be saved over them any more, so
/// the one thing left for the app to do is close.
static MUST_CLOSE: AtomicBool = AtomicBool::new(false);

/// Before the config is read: the whole sync, if one is set up. Never an error to the caller: without a network
/// the client starts with this device's own files, and the next sync sends and takes what this one could not.
pub fn at_launch() {
    let Some(s) = load() else { return };
    // Mods downloaded during the last run go in first, so the sync finds them installed and switches them on.
    let placed = mods::apply(&staged_dir(), &crate::config::mods_dir());
    if !placed.is_empty() {
        log::info!("settings sync: mods put in place: {}", placed.join(", "));
    }
    let started = Instant::now();
    let told = match whole(&s, LAUNCH_BUDGET) {
        Ok(r) => {
            let (lines, tell) = describe(&r);
            log::info!("settings sync in {} ms: {}", started.elapsed().as_millis(), lines.join(" "));
            (lines, tell, false)
        }
        Err(e) => {
            log::warn!("settings sync did not run: {e:#}");
            (vec![format!("The settings sync did not run: {e:#}")], false, true)
        }
    };
    *LAUNCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(told);
    // The mods this device has not got are downloaded while the client runs, and put in place at the next start.
    std::thread::spawn(|| {
        let Some((_, tree)) = engine::known(&state_dir()) else { return };
        let (staged, failed) = stage_mods(&tree);
        let mut lines = failed.iter().map(|f| format!("Mod not downloaded: {f}")).collect::<Vec<_>>();
        if !staged.is_empty() {
            lines.insert(0, format!("Mods downloaded, in use from the next start: {}", staged.join(", ")));
        }
        if lines.is_empty() {
            return;
        }
        log::info!("settings sync: {}", lines.join(" "));
        if let Some(told) = LAUNCH.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            told.0.extend(lines);
        }
    });
}

/// On going to the background: the client's config is saved (`save`; an app here is never closed the way a
/// desktop's is, so this is when its settings reach the disk), then this device's changes are sent, on a thread of
/// their own inside the time the system gives (src/ios/lifecycle.rs asks for it).
pub fn in_background(save: impl FnOnce()) {
    if MUST_CLOSE.load(Ordering::Relaxed) {
        std::process::exit(0);
    }
    save();
    let Some(s) = load() else { return };
    if SENDING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        match engine::send(&paths(), &mut hub(&s, Duration::from_secs(20)), &state_dir(), &s.name) {
            Ok(sent) if sent.is_empty() => {}
            Ok(sent) => log::info!("settings sync: {} file(s) sent from the background", sent.len()),
            Err(e) => log::warn!("settings sync: nothing sent from the background: {e:#}"),
        }
        SENDING.store(false, Ordering::Relaxed);
    });
}

/// A sync by hand's result: the sync's, the mods put in place, and a line for each mod that failed.
type ByHand = (Report, Vec<String>, Vec<String>);

/// A sync by hand, from the login screen: the mods the repo pins first (downloaded and put in place at once: the
/// app closes afterwards if anything changed), then the whole sync, which then finds them installed.
fn by_hand(s: &Setup) -> anyhow::Result<ByHand> {
    let budget = Duration::from_secs(300);
    let tree = hub(s, budget).head()?.map(|(_, tree)| tree).unwrap_or_default();
    let (_, failed) = stage_mods(&tree);
    let placed = mods::apply(&staged_dir(), &crate::config::mods_dir());
    Ok((whole(s, budget)?, placed, failed))
}

/// The login screen's window.
#[derive(Default)]
struct Ui {
    open: bool,
    /// The fields, filled from the setup when the window first opens.
    filled: bool,
    repo: String,
    name: String,
    token: String,
    /// A sync by hand under way, then its lines.
    job: Option<Receiver<Result<ByHand, String>>>,
    lines: Vec<String>,
    /// The launch sync's lines were shown unasked once.
    told: bool,
}

thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui::default());
}

/// A window's title in the plain font at the screen's points. The style's own heading names the modern UI's
/// "strong" font, which is not loaded until the modern UI is (the log's "No font provider has any font for
/// FontFamily::Name("strong")" each time one of these windows opened).
fn title(text: &str, k: f32) -> egui::RichText {
    egui::RichText::new(text).font(egui::FontId::proportional(17.0 * k))
}

/// A window's text and spacing at the screen's own points, `k` egui units each (`touch::points`): egui's scale
/// here follows the client's Interface Size, which on a phone leaves its default text too small to read or hit.
fn scale(ui: &mut egui::Ui, k: f32) {
    let k = k * 1.1;
    let style = ui.style_mut();
    style.text_styles.values_mut().for_each(|f| f.size *= k);
    style.spacing.item_spacing *= k;
    style.spacing.button_padding *= k;
    style.spacing.interact_size *= k;
    style.spacing.icon_width *= k;
}

/// Each frame, while egui runs. `login`: the login screen is up (the one place the setup and a sync by hand are
/// offered: nobody is logged in and no macros are loaded). True while its window is up: the login screen under it
/// then takes no taps or typing (a token typed here would otherwise go into its focused field as well).
pub fn ui(ctx: &egui::Context, login: bool) -> bool {
    UI.with_borrow_mut(|u| {
        if let Some(Ok(result)) = u.job.as_ref().map(|j| j.try_recv()) {
            u.job = None;
            match result {
                Ok((r, placed, failed)) => {
                    u.lines = describe(&r).0;
                    if !placed.is_empty() {
                        u.lines.push(format!("Mods installed or updated: {}", placed.join(", ")));
                    }
                    u.lines.extend(failed.iter().map(|f| format!("Mod not downloaded: {f}")));
                    MUST_CLOSE.store(
                        r.first || !r.updated.is_empty() || !r.removed.is_empty() || !placed.is_empty(),
                        Ordering::Relaxed,
                    );
                }
                Err(e) => u.lines = vec![format!("The sync failed: {e}")],
            }
        }
        if MUST_CLOSE.load(Ordering::Relaxed) {
            closing(ctx, &u.lines);
            return true;
        }
        if !login {
            u.open = false;
            return false;
        }
        let launch = LAUNCH.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some((lines, tell, _)) = &launch
            && *tell
            && !std::mem::replace(&mut u.told, true)
        {
            (u.open, u.lines) = (true, lines.clone());
        }
        let failed = launch.as_ref().is_some_and(|l| l.2);
        let k = super::touch::points(ctx);
        let label = match (load().is_some(), failed) {
            (false, _) => "Settings sync: set up",
            (true, true) => "Settings sync: did not run",
            (true, false) => "Settings sync",
        };
        egui::Area::new(egui::Id::unique("ios settings sync button"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::LEFT_TOP, [12.0 * k, 12.0 * k])
            .show(ctx, |ui| {
                scale(ui, k);
                if ui
                    .add(
                        egui::Button::new(label)
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .min_size(egui::vec2(0.0, 36.0 * k)),
                    )
                    .clicked()
                {
                    u.open = !u.open;
                    if u.open && u.lines.is_empty() {
                        u.lines = launch.map(|l| l.0).unwrap_or_default();
                    }
                }
            });
        // Escape, or a controller's cancel (which is that key to the windows), closes it. The frame's keys are
        // still the window's: the login screen under it would take the same Escape and move to its Exit.
        let was_open = u.open;
        if u.open && u.job.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            u.open = false;
        }
        if u.open {
            window(ctx, u);
        }
        was_open || u.open
    })
}

fn window(ctx: &egui::Context, u: &mut Ui) {
    let k = super::touch::points(ctx);
    if !std::mem::replace(&mut u.filled, true) {
        let s = load();
        u.repo = s.as_ref().map(|s| s.repo.clone()).unwrap_or_default();
        u.name = s.as_ref().map_or_else(|| "iPhone".to_string(), |s| s.name.clone());
        u.token = s.map(|s| s.token).unwrap_or_default();
    }
    // At the top, over the title's logo: the login form's own buttons take taps wherever they are.
    egui::Window::new(title("Settings sync", k))
        .id(egui::Id::unique("ios settings sync"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0 * k])
        // Scrolls on a screen too short for it (held sideways).
        .vscroll(true)
        .max_height(ctx.content_rect().height() - 116.0 * k)
        .show(ctx, |ui| {
            scale(ui, k);
            ui.set_width((ctx.content_rect().width() - 48.0 * k).min(460.0 * k));
            ui.label("Macros, mod settings and game options, kept the same on every machine through your settings repo on GitHub.");
            ui.add_space(6.0 * k);
            egui::Grid::new("ios settings sync fields").num_columns(2).show(ui, |ui| {
                ui.label("Repository");
                ui.add(egui::TextEdit::singleline(&mut u.repo).hint_text("owner/name").desired_width(f32::INFINITY));
                ui.end_row();
                ui.label("This device");
                ui.add(egui::TextEdit::singleline(&mut u.name).desired_width(f32::INFINITY));
                ui.end_row();
                ui.label("Token");
                ui.add(
                    egui::TextEdit::singleline(&mut u.token)
                        .password(true)
                        .hint_text("a fine-grained token for that repo: Contents, read and write")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();
            });
            ui.add_space(6.0 * k);
            let ready = u.repo.trim().split('/').filter(|p| !p.is_empty()).count() == 2 && !u.token.trim().is_empty();
            ui.horizontal(|ui| {
                let busy = u.job.is_some();
                if ui.add_enabled(ready && !busy, egui::Button::new("Save and sync now").min_size(egui::vec2(0.0, 36.0 * k))).clicked()
                {
                    let s = Setup {
                        repo: u.repo.trim().to_string(),
                        name: if u.name.trim().is_empty() { "iPhone".into() } else { u.name.trim().to_string() },
                        token: u.token.trim().to_string(),
                    };
                    match save(&s) {
                        Ok(()) => {
                            let (tx, rx) = channel();
                            std::thread::spawn(move || {
                                let result = by_hand(&s);
                                match &result {
                                    Ok((r, placed, failed)) => log::info!(
                                        "settings sync by hand: {} mods placed: [{}] failed: [{}]",
                                        describe(r).0.join(" "),
                                        placed.join(", "),
                                        failed.join("; ")
                                    ),
                                    Err(e) => log::warn!("settings sync by hand failed: {e:#}"),
                                }
                                let _ = tx.send(result.map_err(|e| format!("{e:#}")));
                            });
                            (u.job, u.lines) = (Some(rx), vec!["Syncing...".into()]);
                        }
                        Err(e) => u.lines = vec![format!("The setup could not be saved: {e:#}")],
                    }
                }
                if ui.add_enabled(!busy, egui::Button::new("Close").min_size(egui::vec2(0.0, 36.0 * k))).clicked() {
                    u.open = false;
                }
            });
            for line in &u.lines {
                ui.add_space(4.0);
                ui.label(line);
            }
        });
    if u.job.is_some() {
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

/// After a sync by hand that changed this device's files: the result, and the one button.
fn closing(ctx: &egui::Context, lines: &[String]) {
    let k = super::touch::points(ctx);
    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("ios settings sync shade")))
        .rect_filled(ctx.content_rect(), 0.0, egui::Color32::from_black_alpha(200));
    egui::Window::new(title("Settings synced", k))
        .id(egui::Id::unique("ios settings sync closing"))
        .order(egui::Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            scale(ui, k);
            ui.set_width((ctx.content_rect().width() - 48.0 * k).min(460.0 * k));
            for line in lines {
                ui.label(line);
                ui.add_space(4.0);
            }
            ui.label("This device's settings changed. vana-client closes now so that they are read at the next start: open it again.");
            ui.add_space(8.0);
            if ui.add(egui::Button::new("Close vana-client").min_size(egui::vec2(0.0, 40.0 * k))).clicked() {
                // Nothing is saved on the way out: the client's config in memory is from before the sync.
                std::process::exit(0);
            }
        });
}
