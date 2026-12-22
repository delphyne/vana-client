//! The battle menu's suggestion rows (not retail; docs/modern-ui.md "Recommendations"): the Suggestions mod picks
//! them (its rules over the game's state) and fills the battle_rows slot; the modern battle menu shows them above its
//! commands, rides them with its cursor and opens a row's spell family as a submenu. It never acts by itself.

use super::World;

/// What a row uses: a spell id, or an ability table index (job abilities and weapon skills).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Spell(u16),
    Ability(u16),
}

/// A row: its action, who it is for (a party member's name), why, and a spell family's castable spells with the
/// family's name (the row's submenu; empty with one spell).
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub action: Action,
    pub target: Option<String>,
    pub reason: String,
    pub group: Vec<u16>,
    pub label: Option<String>,
}

impl Suggestion {
    /// A battle_rows slot row (its shape checked by ui.native.slot): {kind, id, target, reason, label, group}.
    pub fn from_row(v: &serde_json::Value) -> Option<Self> {
        let id = v.get("id")?.as_u64()? as u16;
        let action = match v.get("kind")?.as_str()? {
            "spell" => Action::Spell(id),
            "ability" => Action::Ability(id),
            _ => return None,
        };
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        Some(Self {
            action,
            target: text("target"),
            reason: text("reason").unwrap_or_default(),
            label: text("label"),
            group: v
                .get("group")
                .and_then(|g| g.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u16)).collect())
                .unwrap_or_default(),
        })
    }
}

/// The battle menu's rows: the mod's (the battle_rows slot), modern UI only; the cursor and an open submenu dropped
/// while the menu is not up. When the rows change the cursor stays on its row (`follow`), and a row's open submenu
/// stays on its spell when the mod regroups its family. `most` is a skin's limit on the rows (the first ones are
/// kept); none takes them all.
pub fn refresh_root(w: &mut World, most: Option<usize>) {
    if !w.modern || w.action_menu.is_none() || w.prompt.is_some() {
        (w.suggest_sel, w.suggest_sub) = (None, None);
    } else if w.suggest_sel.is_none() {
        w.suggest_sub = None;
    }
    let v = most_rows(w.lua.slot("battle_rows").filter(|_| w.modern).unwrap_or_default(), most);
    if v != w.battle_src {
        let on = w.suggest_sel.zip(w.suggest_sub).and_then(|(k, c)| w.battle_rows.get(k)?.group.get(c).copied());
        let rows: Vec<Suggestion> =
            v.as_array().map(|a| a.iter().filter_map(Suggestion::from_row).collect()).unwrap_or_default();
        w.suggest_sel = w.suggest_sel.map(|k| follow(&w.battle_rows, &rows, k));
        w.battle_rows = rows;
        w.battle_src = v;
        if let (Some(k), Some(_)) = (w.suggest_sel, w.suggest_sub) {
            w.suggest_sub =
                w.battle_rows.get(k).filter(|s| s.group.len() > 1).map(|s| {
                    on.and_then(|id| s.group.iter().position(|&g| g == id)).unwrap_or_else(|| family_start(s))
                });
        }
    }
}

/// The slot's value cut to its first `most` rows (none: as it is).
fn most_rows(mut v: serde_json::Value, most: Option<usize>) -> serde_json::Value {
    if let (Some(n), Some(rows)) = (most, v.as_array_mut()) {
        rows.truncate(n);
    }
    v
}

/// Where the cursor goes when the rows change under it (not retail: the rows are ours): on row `k`'s row in the new
/// ones, so a row the mod puts above it moves it down with its row, and Enter picks what the player was on. The same
/// action for the same target, else the same family (`label`, for the same target: the mod may have chosen another
/// spell of it). When its row is gone the cursor keeps its place, so the row that comes next is under it.
fn follow(old: &[Suggestion], new: &[Suggestion], k: usize) -> usize {
    let Some(was) = old.get(k) else { return k };
    new.iter()
        .position(|s| s.action == was.action && s.target == was.target)
        .or_else(|| {
            was.label
                .as_ref()
                .and_then(|l| new.iter().position(|s| s.label.as_ref() == Some(l) && s.target == was.target))
        })
        .unwrap_or(k)
}

/// Left or Right from row `k` of `n` that stand in `columns`, read across: the one beside it, or none at the edge.
pub fn across(k: usize, n: usize, columns: usize, key: egui::Key) -> Option<usize> {
    match key {
        egui::Key::ArrowRight if k % columns + 1 < columns && k + 1 < n => Some(k + 1),
        egui::Key::ArrowLeft if !k.is_multiple_of(columns) => Some(k - 1),
        _ => None,
    }
}

/// Up or Down from row `k` of `n` that stand in `columns`: the one over or under it (a short last line's last), or none
/// where the commands come next.
pub fn along(k: usize, n: usize, columns: usize, down: bool) -> Option<usize> {
    if down { (k / columns < (n - 1) / columns).then(|| (k + columns).min(n - 1)) } else { k.checked_sub(columns) }
}

/// Where a family row's submenu opens: on the suggested spell.
pub fn family_start(s: &Suggestion) -> usize {
    match s.action {
        Action::Spell(id) => s.group.iter().position(|&g| g == id).unwrap_or(0),
        Action::Ability(_) => 0,
    }
}

/// The keys of a suggestion's family submenu: on a family row Right or Enter opens it, on the suggested spell; open,
/// Up / Down move, Enter casts that spell, Left / Escape close it. True when the key was the submenu's.
pub fn family_key(w: &mut World, on: Option<usize>, key: egui::Key) -> bool {
    use crate::audio::Ui as Se;
    let Some(s) = on.and_then(|k| w.battle_rows.get(k)).filter(|s| s.group.len() > 1).cloned() else {
        w.suggest_sub = None;
        return false;
    };
    let n = s.group.len();
    match (w.suggest_sub, key) {
        (None, egui::Key::ArrowRight | egui::Key::Enter) => {
            w.suggest_sub = Some(family_start(&s));
            w.sounds.push(Se::Select as u32);
        }
        (None, _) => return false,
        (Some(c), egui::Key::ArrowUp | egui::Key::ArrowDown) => {
            w.suggest_sub = Some(if key == egui::Key::ArrowDown { (c + 1) % n } else { (c + n - 1) % n });
            w.sounds.push(Se::Cursor as u32);
        }
        (Some(c), egui::Key::Enter) => {
            w.suggest_sub = None;
            super::listsearch::pick_root(w, Action::Spell(s.group[c.min(n - 1)]), s.target.as_deref(), on);
        }
        (Some(_), egui::Key::ArrowLeft | egui::Key::Escape) => {
            w.suggest_sub = None;
            w.sounds.push(Se::Cancel as u32);
        }
        (Some(_), _) => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skin's limit keeps the slot's first rows; none, or a value that is no list, is left as it is.
    #[test]
    fn most_rows_keeps_the_first() {
        let v =
            serde_json::json!([{"kind": "spell", "id": 1}, {"kind": "spell", "id": 2}, {"kind": "ability", "id": 3}]);
        assert_eq!(most_rows(v.clone(), None), v);
        assert_eq!(most_rows(v.clone(), Some(8)), v);
        assert_eq!(
            most_rows(v.clone(), Some(2)),
            serde_json::json!([{"kind": "spell", "id": 1}, {"kind": "spell", "id": 2}])
        );
        assert_eq!(most_rows(v, Some(0)), serde_json::json!([]));
        assert_eq!(most_rows(serde_json::Value::Null, Some(2)), serde_json::Value::Null);
    }

    /// Three rows in two columns: 0 1 over 2. One column is a plain list.
    #[test]
    fn the_cursor_walks_the_columns() {
        use egui::Key::{ArrowLeft, ArrowRight};
        assert_eq!((across(0, 3, 2, ArrowRight), across(1, 3, 2, ArrowRight)), (Some(1), None));
        assert_eq!((across(1, 3, 2, ArrowLeft), across(2, 3, 2, ArrowLeft)), (Some(0), None));
        assert_eq!(across(2, 3, 2, ArrowRight), None);
        assert_eq!((along(0, 3, 2, true), along(1, 3, 2, true), along(2, 3, 2, true)), (Some(2), Some(2), None));
        assert_eq!((along(2, 3, 2, false), along(1, 3, 2, false)), (Some(0), None));
        assert_eq!((along(0, 3, 1, true), along(2, 3, 1, true), along(0, 3, 1, false)), (Some(1), None, None));
        assert_eq!((across(1, 3, 1, ArrowRight), across(1, 3, 1, ArrowLeft)), (None, None));
    }

    fn row(action: Action, target: Option<&str>, label: Option<&str>) -> Suggestion {
        Suggestion {
            action,
            target: target.map(str::to_string),
            reason: String::new(),
            group: Vec::new(),
            label: label.map(str::to_string),
        }
    }

    #[test]
    fn the_cursor_follows_its_row() {
        let stun = row(Action::Spell(252), None, Some("Stun"));
        let cure = row(Action::Spell(3), Some("Raven"), Some("Cure"));
        let protect = row(Action::Spell(43), Some("Lyn"), Some("Protect"));
        let old = [cure.clone(), protect.clone()];
        // A row put above: the cursor moves down with its row.
        assert_eq!(follow(&old, &[stun.clone(), cure.clone(), protect.clone()], 0), 1);
        assert_eq!(follow(&old, &[stun.clone(), cure.clone(), protect.clone()], 1), 2);
        // Its row gone: the cursor keeps its place (the next row comes under it).
        assert_eq!(follow(&old, std::slice::from_ref(&protect), 0), 0);
        // The family's other spell for the same target is the same row; the same spell for someone else is not.
        let cure4 = row(Action::Spell(4), Some("Raven"), Some("Cure"));
        assert_eq!(follow(&old, &[protect.clone(), cure4], 0), 1);
        let cure_lyn = row(Action::Spell(3), Some("Lyn"), Some("Cure"));
        assert_eq!(follow(&old, &[stun, cure_lyn, protect], 0), 0);
        // No row under the cursor before (out of range): unchanged.
        assert_eq!(follow(&old, &[cure], 5), 5);
    }
}
