//! The modern Command Menu (the main menu, "-"): the retail menu's rows, organised in categories with the pack's
//! icons; a category opens its rows in a submenu beside it. Arrows and Enter or the mouse; a pick runs the retail row
//! (client/mod.rs's menu dispatch) through `World::menu_click`.

use super::super::{World, menu_disabled_on, monstrosity};
use super::menugrid::{Cell, Grid};
use super::{Panels, Title};
use crate::audio::Ui as Se;

/// A row: its label, the pack's icon, and the retail row it runs (page, child) or the submenu it opens.
pub struct Entry {
    label: &'static str,
    icon: &'static str,
    kind: Kind,
}

enum Kind {
    Row(u8, u16),
    Sub(&'static [Entry]),
    /// Ours: the Journal on its Records of Eminence tab (retail reaches them through Quests).
    Roe,
    /// Ours: the GM window (gmwin.rs), listed only while the server gives a GM level above 0.
    Gm,
}

const fn row(label: &'static str, icon: &'static str, page: u8, id: u16) -> Entry {
    Entry { label, icon, kind: Kind::Row(page, id) }
}

const SOCIAL: &[Entry] = &[
    row("Party", "icons/party", 0, 6),
    row("Trade", "icons/trade", 0, 7),
    row("Linkshell", "icons/linkshell", 0, 9),
    row("Search", "icons/find", 0, 8),
    row("Communication", "icons/emote", 1, 9),
    row("View House", "icons/mog_house", 1, 4),
    row("Set Bazaar", "icons/currency", 1, 5),
];
const JOURNAL: &[Entry] = &[
    row("Missions", "icons/quest", 1, 1),
    row("Quests", "icons/quest_log", 1, 2),
    Entry { label: "Records of Eminence", icon: "icons/quest_log", kind: Kind::Roe },
    row("Key Items", "icons/key", 1, 3),
];
const WORLD: &[Entry] = &[
    row("Map", "icons/map", 0, 12),
    row("Region Info", "icons/find", 0, 11),
    row("Current Time", "icons/timer", 1, 10),
];
const SYSTEM: &[Entry] = &[
    row("Macros", "icons/macro", 1, 6),
    row("Config", "icons/config", 1, 7),
    row("Help Desk", "icons/help", 1, 8),
    row("Log Out", "icons/cancel", 1, 12),
    row("Shut Down", "icons/system", 1, 11),
];
const TOP: &[Entry] = &[
    row("Status", "icons/status", 0, 1),
    row("Equipment", "icons/equipment", 0, 2),
    row("Items", "icons/items", 0, 4),
    row("Magic", "icons/magic", 0, 3),
    row("Abilities", "icons/abilities", 0, 5),
    Entry { label: "Social", icon: "icons/party", kind: Kind::Sub(SOCIAL) },
    Entry { label: "Journal", icon: "icons/quest_log", kind: Kind::Sub(JOURNAL) },
    Entry { label: "Map", icon: "icons/map", kind: Kind::Sub(WORLD) },
    row("Synthesis", "icons/craft", 0, 10),
    Entry { label: "System", icon: "icons/system", kind: Kind::Sub(SYSTEM) },
];
/// In the Mog House retail's row 12 is Mog House, not Map (FUN_1013ff90): a separate row here, the map's
/// category keeping Region Info and Current Time.
const WORLD_MH: &[Entry] = &[row("Region Info", "icons/find", 0, 11), row("Current Time", "icons/timer", 1, 10)];
const TOP_MH: &[Entry] = &[
    row("Status", "icons/status", 0, 1),
    row("Equipment", "icons/equipment", 0, 2),
    row("Items", "icons/items", 0, 4),
    row("Magic", "icons/magic", 0, 3),
    row("Abilities", "icons/abilities", 0, 5),
    row("Mog House", "icons/mog_house", 0, 12),
    Entry { label: "Social", icon: "icons/party", kind: Kind::Sub(SOCIAL) },
    Entry { label: "Journal", icon: "icons/quest_log", kind: Kind::Sub(JOURNAL) },
    Entry { label: "World", icon: "icons/map", kind: Kind::Sub(WORLD_MH) },
    row("Synthesis", "icons/craft", 0, 10),
    Entry { label: "System", icon: "icons/system", kind: Kind::Sub(SYSTEM) },
];

const GM: Entry = Entry { label: "Game Master", icon: "icons/system", kind: Kind::Gm };

/// The top level: the Mog House's in the Mog House (not in Monstrosity, whose row 12 stays the map), and Game
/// Master last for a GM.
fn top(w: &World) -> Vec<&'static Entry> {
    let list = if w.myroom.is_some() && !monstrosity::active(w) { TOP_MH } else { TOP };
    list.iter().chain((w.gm.level > 0).then_some(&GM)).collect()
}

/// The top level's and Journal's rows (label, icon, opens a submenu), for modern-shot's row comparison.
pub(super) fn sample() -> [Vec<(&'static str, &'static str, bool)>; 2] {
    let rows = |l: &[Entry]| l.iter().map(|e| (e.label, e.icon, matches!(e.kind, Kind::Sub(_)))).collect();
    [rows(TOP), rows(JOURNAL)]
}

/// The menu's cursor: the top row, and the submenu's row while one is open.
#[derive(Clone, Copy, Debug, Default)]
pub struct CmdMenu {
    pub top: usize,
    /// The number of its rows while the cursor is on the row that goes back (a compact menu's, `key`).
    pub sub: Option<usize>,
    /// The submenu opens at the menu's left: no room at its right (the menu at the screen's right edge, its default).
    /// The category rows' arrows point that way.
    pub left: bool,
}

/// A row's label where the retail menu swaps it (FUN_10140070): Customization in Monstrosity.
fn label(w: &World, e: &Entry) -> &'static str {
    match e.kind {
        Kind::Row(0, 2) if monstrosity::active(w) => "Customization",
        _ => e.label,
    }
}

fn disabled(w: &World, e: &Entry) -> bool {
    match e.kind {
        Kind::Row(page, id) => menu_disabled_on(w, page).contains(&id),
        // As Quests.
        Kind::Roe => menu_disabled_on(w, 1).contains(&2),
        Kind::Sub(_) | Kind::Gm => false,
    }
}

/// Up / Down move (wrapping, 0001), Right / Enter open a category (0002), Left / Escape go back (0003), Enter on a row
/// runs it; Escape on the top level closes the menu. Ours: where a skin stands the rows in columns, the arrows only
/// move, by the cells on the screen (menugrid.rs), and a category opens with Enter; in a category that has the menu's
/// place, the row that goes back is a cell too.
pub fn key(w: &mut World, key: egui::Key) {
    use egui::Key as K;
    let mut c = w.cmd;
    let top = top(w);
    c.top = c.top.min(top.len() - 1);
    let sub = match top[c.top].kind {
        Kind::Sub(s) => Some(s),
        Kind::Row(..) | Kind::Roe | Kind::Gm => None,
    };
    // The rows of the list the cursor is in. In columns a category has the menu's place, under the row that goes back.
    let (n, columns, back) = match c.sub {
        None => (top.len(), super::command_columns(false), false),
        Some(_) => {
            let columns = super::command_columns(true);
            (sub.map_or(1, |s| s.len()), columns, columns > 1)
        }
    };
    let k = c.sub.unwrap_or(c.top);
    let at = if back && k >= n { Cell::Suggestion(0) } else { Cell::Command(k.min(n - 1)) };
    let grid = Grid { suggestions: usize::from(back), across: 1, commands: n, columns, rows: 0, more: false };
    if let Some(to) = grid.step(at, key) {
        let k = if let Cell::Command(k) = to { k } else { n };
        match c.sub {
            None => c.top = k,
            Some(_) => c.sub = Some(k),
        }
        w.sounds.push(Se::Cursor as u32);
        w.cmd = c;
        return;
    }
    match (c.sub, key) {
        // Right gets here in one column only.
        (None, K::ArrowRight | K::Enter) if sub.is_some() => {
            c.sub = Some(0);
            w.sounds.push(Se::Select as u32);
        }
        (None, K::Enter) => pick(w, top[c.top]),
        (Some(k), K::Enter) => {
            if back && k >= n {
                c.sub = None;
                w.sounds.push(Se::Cancel as u32);
            } else if let Some(e) = sub.and_then(|s| s.get(k)) {
                pick(w, e);
            }
        }
        (Some(_), K::ArrowLeft | K::Escape) => {
            c.sub = None;
            w.sounds.push(Se::Cancel as u32);
        }
        (None, K::Escape) => w.menu = None,
        _ => {}
    }
    w.cmd = c;
}

/// What the top bar shows for the cursor: a retail row's (page, child), else a title and help of ours.
pub enum BarFocus {
    Row(u8, u16),
    Text(&'static str, String),
}

pub fn bar_focus(w: &World) -> BarFocus {
    let c = w.cmd;
    let list = top(w);
    let top = list[c.top.min(list.len() - 1)];
    let e = match (&top.kind, c.sub) {
        (Kind::Sub(s), Some(k)) => s.get(k).unwrap_or(top),
        _ => top,
    };
    match e.kind {
        Kind::Row(page, id) => BarFocus::Row(page, id),
        Kind::Roe => {
            BarFocus::Text("Records of Eminence", "View your Records of Eminence objectives and progress.".into())
        }
        Kind::Gm => BarFocus::Text("Game Master", format!("GM commands for your level ({}).", w.gm.level)),
        Kind::Sub(s) => BarFocus::Text(e.label, s.iter().map(|r| label(w, r)).collect::<Vec<_>>().join(", ") + "."),
    }
}

/// A row: refused with 0004 while disabled, else the retail row runs.
fn pick(w: &mut World, e: &Entry) {
    if disabled(w, e) && !matches!(e.kind, Kind::Sub(_)) {
        w.sounds.push(Se::Error as u32);
        return;
    }
    match e.kind {
        Kind::Row(page, id) => w.menu_click = Some((page, id)),
        Kind::Roe => {
            w.menu_click = Some((1, 2));
            w.journal_roe = Some(0);
        }
        Kind::Gm => {
            w.gm.open = true;
            w.menu = None;
            w.sounds.push(Se::Select as u32);
        }
        Kind::Sub(_) => {}
    }
}

/// One list of rows; the row clicked.
fn rows(
    ui: &mut egui::Ui,
    m: &super::Modern,
    w: &World,
    list: &[&Entry],
    cursor: Option<usize>,
    open: Option<usize>,
    left: bool,
    columns: usize,
) -> Option<usize> {
    let mut clicked = None;
    let mut one = |ui: &mut egui::Ui, k: usize, e: &Entry| {
        let on = cursor == Some(k) || open == Some(k);
        let resp = super::rows::menu_row(
            ui,
            m,
            e.icon,
            label(w, e),
            on,
            disabled(w, e),
            matches!(e.kind, Kind::Sub(_)),
            left,
            false,
        );
        if resp.clicked() {
            clicked = Some(k);
        }
    };
    if columns > 1 {
        // Ours (not retail; a skin's, ui.skin.panel("command", {columns = n})): down the first column, then down
        // the next (`menugrid::Grid::lines` has the same cells for the keys).
        ui.columns(columns, |cols| {
            for (c, ui) in cols.iter_mut().enumerate() {
                let (from, len) = super::column_span(c, list.len(), columns);
                for (k, e) in list.iter().enumerate().skip(from).take(len) {
                    one(ui, k, e);
                }
            }
        });
    } else {
        for (k, e) in list.iter().enumerate() {
            one(ui, k, e);
        }
    }
    clicked
}

/// The submenu's width and its gap from the menu.
const SUB_WIDTH: f32 = 250.0;
const SUB_GAP: f32 = 12.0;

pub fn draw(p: &mut Panels, w: &mut World) {
    if w.menu.is_none() || w.main_off {
        return;
    }
    let m = p.m;
    // Ours (not retail): a skin may give the menu a width, leave out its title row and give columns for its rows
    // (ui.skin.panel("command", ...)).
    let look = m.hud.get();
    let (width, titled, columns) = (look.command_width, look.command_title, look.command_columns.max(1));
    // On a screen with no room for the menu beside the window it opened (a phone), the window stands alone: the
    // menu drew over it, and nothing in the window could be reached. The menu is back when the window closes.
    // (Room for the window, the menu and a submenu: the submenu opens over the window's place.)
    // iOS (not retail): the menu ends left of the round buttons' column (src/ios/touch.rs).
    let column = if cfg!(target_os = "ios") { 100.0 } else { 0.0 };
    if m.rects
        .borrow()
        .get("window")
        .is_some_and(|r| r.width() + SUB_GAP + width + SUB_GAP + SUB_WIDTH > p.ctx.content_rect().width() - column)
    {
        return;
    }
    let list_top = top(w);
    w.cmd.top = w.cmd.top.min(list_top.len() - 1);
    let c = w.cmd;
    // Ours (not retail): on a narrow screen a category opens in the menu's own panel, its rows in the menu's place
    // under a row that goes back. Beside the menu a submenu would stand over what the screen has no other room
    // for (the party list, the chat window).
    if let (true, Kind::Sub(list), Some(sub)) = (super::narrow(p.ctx), &list_top[c.top].kind, c.sub) {
        let (cat, list) = (list_top[c.top], *list);
        let (mut back, mut sub_click) = (false, None);
        let on_back = columns > 1 && sub >= list.len();
        // Without its title row the row that goes back names the category.
        let (title, back_label) = if titled {
            (Some(Title { icon: Some(cat.icon), text: cat.label, note: None, name: false }), "Menu")
        } else {
            (None, cat.label)
        };
        p.panel("command", title, width, |ui| {
            let resp =
                super::rows::menu_row(ui, m, "controls/arrow_left", back_label, on_back, false, false, false, false);
            super::kit::pad_badge(
                ui.painter(),
                m,
                resp.rect.right_center() - egui::vec2(18.0, 0.0),
                super::kit::PAD_CANCEL,
            );
            back = resp.clicked();
            sub_click = rows(ui, m, w, &list.iter().collect::<Vec<_>>(), Some(sub), None, false, columns);
        });
        if back {
            w.cmd.sub = None;
            w.sounds.push(Se::Cancel as u32);
        } else if let Some(k) = sub_click
            && let Some(e) = list.get(k)
        {
            w.cmd.sub = Some(k);
            pick(w, e);
        }
        return;
    }
    let mut top_click = None;
    let title = titled.then_some(Title { icon: None, text: "Menu", note: None, name: false });
    let rect = p.panel("command", title, width, |ui| {
        top_click = rows(ui, m, w, &list_top, c.sub.is_none().then_some(c.top), c.sub.map(|_| c.top), c.left, columns);
    });
    let mut c = w.cmd;
    // A click takes a row (a category opens beside the menu); hovering only lights it.
    if let Some(k) = top_click {
        c.top = k;
        match list_top[k].kind {
            Kind::Sub(_) => {
                c.sub = Some(0);
                w.sounds.push(Se::Select as u32);
            }
            Kind::Row(..) | Kind::Roe | Kind::Gm => pick(w, list_top[k]),
        }
    }
    // The submenu opens at the right of the menu, as the rows' arrows point, level with its category; at the left when
    // it would run past the screen's right edge (the arrows turn to match from the next frame).
    let Some(r) = rect else {
        w.cmd = c;
        return;
    };
    c.left = r.max.x + SUB_GAP + SUB_WIDTH > p.ctx.content_rect().max.x;
    w.cmd = c;
    let Kind::Sub(list) = list_top[c.top].kind else { return };
    let Some(sub) = c.sub else { return };
    let x = if c.left { r.min.x - SUB_GAP - SUB_WIDTH } else { r.max.x + SUB_GAP };
    let mut sub_click = None;
    p.panel_at(
        "command sub",
        Some(Title { icon: Some(list_top[c.top].icon), text: list_top[c.top].label, note: None, name: false }),
        SUB_WIDTH,
        egui::pos2(x, r.min.y),
        |ui| {
            sub_click = rows(ui, m, w, &list.iter().collect::<Vec<_>>(), Some(sub), None, false, 1);
        },
    );
    if let Some(k) = sub_click
        && let Some(e) = list.get(k)
    {
        w.cmd.sub = Some(k);
        pick(w, e);
    }
}
