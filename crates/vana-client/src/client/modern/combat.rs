//! The modern combat window: the retail action menu (`World::action_menu`, playermo / mp_pmode) in the pack's
//! buttons, with icons; its keys stay the retail menu's. Hover moves the cursor, a click runs the command (through
//! `World::action_click`), the arrow of a command with a Right function (Call for Help / Disengage swap, Magic's
//! magselec, Chat's chat mode) runs that.

use super::super::magic::Kind;
use super::super::suggest::Action;
use super::super::{World, combat, listsearch, magic, monstrosity, suggest};
use super::menugrid::{Cell, Grid};
use super::{Panels, Title, paint};
use egui::{Align2, Color32, FontFamily, FontId, Sense, pos2, vec2};

/// A command's label (the retail label sprites, LABELS at 0x103634f8) and the pack's icon.
fn command(c: u8) -> (&'static str, &'static str) {
    match c {
        1 | 0x15 | 0x41 => ("Attack", "icons/attack"),
        2 => ("Call for Help", "icons/warning"),
        3 | 0x45 => ("Disengage", "icons/disengage"),
        4 | 5 | 0x40 => ("Chat", "icons/chat"),
        6 => ("Talk", "icons/emote"),
        7 | 0x44 => ("Abilities", "icons/abilities"),
        8 | 0x43 => ("Magic", "icons/magic"),
        9 => ("Items", "icons/items"),
        0xa | 0xb | 0x46 => ("Check", "icons/check"),
        0xc | 0x47 => ("Treasure", "icons/currency"),
        0xd => ("Fish", "icons/craft"),
        0xe => ("Dig", "icons/materials"),
        0xf => ("Dismount", "icons/mount"),
        0x10 => ("Invite", "icons/party_invite"),
        0x11 => ("Disband", "icons/cancel"),
        0x12 | 0x42 => ("Switch Target", "icons/target_next"),
        0x13 | 0x14 => ("Trade", "icons/trade"),
        0x16 => ("Quarry", "icons/aggro"),
        0x17 => ("Scout", "icons/find"),
        0x18 => ("Sprint", "icons/haste"),
        0x19 => ("Trust", "icons/party"),
        0x1a => ("Release", "icons/cancel"),
        0x1b => ("Request", "icons/party_invite"),
        _ => ("", "icons/help"),
    }
}

/// The commands with a Right function (the retail labels' arrows).
fn has_right(c: u8) -> bool {
    matches!(c, 2 | 3 | 4 | 5 | 8 | 0x40 | 0x43)
}

pub fn draw(p: &mut Panels, w: &mut World) {
    // Ours (not retail): a skin may say how many of a mod's rows the menu shows (ui.skin.panel("combat",
    // {suggestions = n})); the rows past that are not in the menu at all, for the cursor as for the eye.
    suggest::refresh_root(w, p.m.hud.get().combat_suggestions);
    let Some(menu) = w.action_menu.clone().filter(|_| w.prompt.is_none()) else { return };
    let m = p.m;
    // On a narrow or a short screen the categories and the list stand in the menu's place (`super::action_panel`):
    // the menu is not drawn under them, and is back when they close.
    if super::one_action_panel(p.ctx, m) && super::lists::over_menu(w) {
        return;
    }
    // Ours: the suggestions above the commands (suggest.rs); the cursor rides them as one ring with the commands.
    let sugg = w.battle_rows.clone();
    let on_sugg = w.suggest_sel.filter(|&k| k < sugg.len());
    let shown: Vec<(String, Option<(egui::TextureId, egui::Rect)>, bool)> = sugg
        .iter()
        .map(|s| {
            let (kind, id) = match s.action {
                Action::Spell(id) => (Kind::Magic, id),
                Action::Ability(id) => (Kind::Ability, id),
            };
            // A family row reads the family's name ("Fire", "Protect"); its spells are in its submenu.
            let name = s.label.clone().unwrap_or_else(|| {
                if kind == Kind::Magic { magic::spell_name(w, id) } else { magic::ability_name(w, id) }
            });
            let label = match &s.target {
                Some(t) => format!("{name}  \u{2192} {t}"),
                None => name,
            };
            let icon = p.gu.and_then(|gu| m.row_icon(p.ctx, gu, w, kind, id));
            let off = match s.action {
                Action::Spell(id) => magic::magic_check(w, id).is_some(),
                Action::Ability(id) => magic::ability_check(w, id).is_some(),
            };
            (label, icon, off)
        })
        .collect();
    let mut s_click = None;
    let sub = on_sugg.zip(w.suggest_sub).filter(|(k, _)| sugg.get(*k).is_some_and(|s| s.group.len() > 1));
    let mut sub_row = None;
    let engaged = w.my_motion.status == 1;
    let target = w.target.and_then(|t| {
        if t == w.my_id {
            Some(monstrosity::my_name(w).to_string())
        } else {
            w.entities.get(&t).map(|e| monstrosity::name(e).to_string())
        }
    });
    let title = if engaged { "Battle" } else { "Commands" };
    let (mut clicked, mut arrow) = (None, None);
    // Ours (not retail): a skin may give the menu a width, leave out its title row and give columns for its commands
    // (ui.skin.panel("combat", ...)); the keys go by the cells on the screen (menugrid.rs). The rows take
    // the skin's row height and least pressed height.
    let look = m.hud.get();
    let columns = look.combat_columns.max(1);
    let across = look.combat_suggestion_columns.max(1);
    // It may also show only so many rows of commands: the last cell then opens the rest under them, and they are open
    // too while the cursor is on one of them.
    let grid = Grid {
        suggestions: sugg.len(),
        across,
        commands: menu.items.len(),
        columns,
        rows: look.combat_rows,
        more: menu.more,
    };
    let fold = grid.fold();
    // The cursor is on the cell that opens them (menugrid.rs); with nothing folded it is on the last command.
    let last = menu.items.len().saturating_sub(1);
    let sel = if fold.is_some() { menu.sel } else { menu.sel.min(last) };
    let on_more = on_sugg.is_none() && sel > last;
    let open = grid.open(if on_sugg.is_some() || on_more { Cell::Fold } else { Cell::Command(sel) });
    let mut turn = false;
    // iOS (not retail): a skin's wide menu ends left of the round buttons' column (src/ios/touch.rs).
    let column = if cfg!(target_os = "ios") { 79.0 } else { 0.0 };
    let room = (p.ctx.content_rect().width() - column).max(160.0);
    let width = look.combat_width.map_or(if sugg.is_empty() { 270.0 } else { 360.0 }, |w| w.min(room));
    let title = look.combat_title.then_some(Title {
        icon: Some("icons/attack"),
        text: title,
        note: target.as_deref(),
        name: true,
    });
    // A slim menu is its rows and little else: no heading over the suggestions, a few points over and under the rows,
    // and a command no taller than what is pressed must be.
    let slim = look.combat_slim;
    let row_h = if slim { m.theme.control(34.0) } else { m.theme.row(34.0) };
    let margin = slim.then(|| egui::Margin { top: 4, bottom: 4, ..m.theme.margin() });
    let show = super::Show { title, size: vec2(width, 0.0), margin, ..Default::default() };
    let panel = p.show("combat", show, |ui, _| {
        if slim {
            ui.spacing_mut().item_spacing.y = 0.0;
        }
        if !sugg.is_empty() {
            if !slim {
                ui.label(egui::RichText::new("Suggested").size(m.theme.small).color(m.theme.color("gold")));
            }
            let mut row = |ui: &mut egui::Ui, k: usize| {
                let (s, (label, icon, off)) = (&sugg[k], &shown[k]);
                // A row the mod gave no reason is one line, a command's height. Two lines are a finger's height
                // already: only a skin's least pressed height makes them taller.
                let reasons = !s.reason.is_empty();
                let h = if reasons { m.theme.control(46.0) } else { row_h };
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                let on = on_sugg == Some(k);
                let face = if on {
                    "controls/list_row_selected"
                } else if resp.hovered() {
                    "controls/list_row_hover"
                } else if *off {
                    "controls/list_row_disabled"
                } else {
                    "controls/list_row_normal"
                };
                let painter = ui.painter();
                super::rows::face(painter, m, r, face, Color32::WHITE);
                if let Some((t, uv)) = icon {
                    painter.image(
                        *t,
                        egui::Rect::from_min_size(
                            pos2(r.min.x + 16.0, if reasons { r.min.y + 6.0 } else { r.center().y - 12.0 }),
                            vec2(24.0, 24.0),
                        ),
                        *uv,
                        Color32::WHITE,
                    );
                }
                let room = r.max.x - r.min.x - 58.0;
                let label = super::one_line(
                    painter,
                    label,
                    FontId::new(m.theme.ui, FontFamily::Name(super::STRONG.into())),
                    super::rows::label_colour(m, on, *off),
                    room,
                );
                if !reasons {
                    let y = r.center().y - label.size().y / 2.0;
                    painter.galley(pos2(r.min.x + 50.0, y), label, Color32::WHITE);
                } else {
                    painter.galley(pos2(r.min.x + 50.0, r.min.y + 5.0), label, Color32::WHITE);
                    let reason = super::one_line(
                        painter,
                        &s.reason,
                        FontId::proportional(m.theme.small),
                        m.theme.color("muted"),
                        room,
                    );
                    painter.galley(pos2(r.min.x + 50.0, r.min.y + 27.0), reason, Color32::WHITE);
                }
                if s.group.len() > 1 {
                    super::rows::more_mark(painter, m, r, on);
                }
                if sub.is_some_and(|(sk, _)| sk == k) {
                    sub_row = Some(r);
                }
                if resp.clicked() {
                    s_click = Some(k);
                }
                ui.add_space(2.0);
            };
            if across > 1 {
                for from in (0..sugg.len()).step_by(across) {
                    ui.columns(across, |cols| {
                        for (ui, k) in cols.iter_mut().zip(from..sugg.len()) {
                            row(ui, k);
                        }
                    });
                }
            } else {
                for k in 0..sugg.len() {
                    row(ui, k);
                }
            }
            if !slim {
                ui.add_space(8.0);
            }
        }
        let mut command_row = |ui: &mut egui::Ui, k: usize, c: u8| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let on = k == sel && on_sugg.is_none();
            // Nothing in it can be used now (status, recasts, MP / TP): greyed, still opens as retail's.
            let off = !magic::command_ready(w, c);
            let face = if on {
                "controls/list_row_selected"
            } else if resp.hovered() {
                "controls/list_row_hover"
            } else if off {
                "controls/list_row_disabled"
            } else {
                "controls/list_row_normal"
            };
            let painter = ui.painter();
            super::rows::face(painter, m, r, face, Color32::WHITE);
            let (label, icon) = command(c);
            // Disengage reads Call for Help once swapped (DAT_10578174).
            let (label, icon) = if c == 3 && menu.call_help { command(2) } else { (label, icon) };
            if let Some(s) = m.art.sprite(icon) {
                painter.add(paint::image(
                    &s,
                    pos2(r.min.x + 20.0, r.center().y - 12.0),
                    24.0,
                    if off { Color32::from_gray(110) } else { Color32::WHITE },
                ));
            }
            let font = FontId::new(m.theme.ui, FontFamily::Name(super::STRONG.into()));
            let ink = super::rows::label_colour(m, on, off);
            if columns > 1 {
                // A column's label is cut to its room (the mark's too, where the command has one).
                let room = r.width() - 52.0 - if has_right(c) { 32.0 } else { 8.0 };
                let label = super::one_line(painter, label, font, ink, room.max(0.0));
                painter.galley(pos2(r.min.x + 52.0, r.center().y - label.size().y / 2.0), label, Color32::WHITE);
            } else {
                painter.text(pos2(r.min.x + 52.0, r.center().y), Align2::LEFT_CENTER, label, font, ink);
            }
            let mut on_arrow = false;
            if has_right(c) {
                let a = super::rows::more_mark(painter, m, r, on);
                on_arrow = resp.hover_pos().is_some_and(|p| a.expand(4.0).contains(p));
            }
            if resp.clicked() {
                if on_arrow { arrow = Some(k) } else { clicked = Some(k) }
            }
            ui.add_space(2.0);
        };
        // The cell that opens the folded commands, or folds them again.
        let mut more_cell = |ui: &mut egui::Ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let face = if on_more {
                "controls/list_row_selected"
            } else if resp.hovered() {
                "controls/list_row_hover"
            } else {
                "controls/list_row_normal"
            };
            super::rows::face(ui.painter(), m, r, face, Color32::WHITE);
            let font = FontId::new(m.theme.ui, FontFamily::Name(super::STRONG.into()));
            let ink = super::rows::label_colour(m, on_more, false);
            for dx in [-7.0, 0.0, 7.0] {
                ui.painter().circle_filled(pos2(r.min.x + 32.0 + dx, r.center().y), 2.0, ink);
            }
            let label = if open { "Less" } else { "More" };
            ui.painter().text(pos2(r.min.x + 52.0, r.center().y), Align2::LEFT_CENTER, label, font, ink);
            turn |= resp.clicked();
            ui.add_space(2.0);
        };
        // The commands `from` on in `cells` cells, the last one the fold's when `more`: down the first column, then down
        // the next (`menugrid::Grid::lines` has the same cells for the keys).
        let mut block = |ui: &mut egui::Ui, from: usize, cells: usize, more: bool| {
            let mut cell = |ui: &mut egui::Ui, i: usize| {
                if more && i + 1 == cells { more_cell(ui) } else { command_row(ui, from + i, menu.items[from + i]) }
            };
            if columns > 1 {
                ui.columns(columns, |cols| {
                    for (c, ui) in cols.iter_mut().enumerate() {
                        let (from, len) = super::column_span(c, cells, columns);
                        for i in from..from + len {
                            cell(ui, i);
                        }
                    }
                });
            } else {
                for i in 0..cells {
                    cell(ui, i);
                }
            }
        };
        match fold {
            None => block(ui, 0, menu.items.len(), false),
            Some(cells) => {
                block(ui, 0, cells, !open);
                if open {
                    block(ui, cells, menu.items.len() - cells + 1, true);
                }
            }
        }
    });
    // The open family's spells beside the panel, level with their row: icon, name, MP.
    let mut sub_click = None;
    if let (Some((k, c)), Some(row), Some(panel)) = (sub, sub_row, panel)
        && let Some(s) = sugg.get(k)
    {
        let rows: Vec<(String, String, Option<(egui::TextureId, egui::Rect)>)> = s
            .group
            .iter()
            .map(|&id| {
                let mp = magic::spell_mp_known(w, id).map_or(String::new(), |mp| format!("{mp} MP"));
                let icon = p.gu.and_then(|gu| m.row_icon(p.ctx, gu, w, Kind::Magic, id));
                (magic::spell_name(w, id), mp, icon)
            })
            .collect();
        let follow = m.moved("suggest family", k * 1000 + c);
        // Beside the panel, or under the row where the panel leaves no room at its right (a skin's wide one).
        let at = if panel.max.x + 6.0 + 260.0 <= p.ctx.content_rect().max.x {
            pos2(panel.max.x + 6.0, row.min.y - 8.0)
        } else {
            pos2(row.min.x, row.max.y + 2.0)
        };
        p.panel_at("suggest family", None, 260.0, at, |ui| {
            let out = super::kit::list(
                ui,
                m,
                "suggest family",
                rows.len(),
                Some(c),
                true,
                follow,
                34.0,
                360.0,
                |_| false,
                |ui, r| {
                    let (name, mp, icon) = &rows[r.index];
                    let painter = ui.painter();
                    if let Some((t, uv)) = icon {
                        painter.image(
                            *t,
                            egui::Rect::from_min_size(
                                pos2(r.rect.min.x + 10.0, r.rect.center().y - 12.0),
                                vec2(24.0, 24.0),
                            ),
                            *uv,
                            Color32::WHITE,
                        );
                    }
                    let mp_r = painter.text(
                        pos2(r.rect.max.x - 10.0, r.rect.center().y),
                        Align2::RIGHT_CENTER,
                        mp,
                        FontId::proportional(m.theme.small),
                        m.theme.color("muted"),
                    );
                    let room = mp_r.min.x - 8.0 - r.rect.min.x - 42.0;
                    let (shown, font) = super::kit::fit(ui, name, &FontId::proportional(m.theme.ui), room, 0.85);
                    ui.painter().text(
                        pos2(r.rect.min.x + 42.0, r.rect.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        font,
                        super::kit::ink(m, r),
                    );
                },
            );
            sub_click = out.clicked;
        });
    }
    if let (Some((k, _)), Some(i)) = (sub, sub_click)
        && let Some(&id) = sugg.get(k).and_then(|s| s.group.get(i))
    {
        let target = sugg[k].target.clone();
        listsearch::pick_root(w, Action::Spell(id), target.as_deref(), Some(k));
        return;
    }
    // A click on a family row opens (or closes) its submenu; on any other row it takes the suggestion.
    if let Some(k) = s_click
        && let Some(s) = sugg.get(k)
    {
        if s.group.len() > 1 {
            let open = w.suggest_sel == Some(k) && w.suggest_sub.is_some();
            (w.suggest_sel, w.suggest_sub) = (Some(k), (!open).then(|| suggest::family_start(s)));
            w.sounds.push(crate::audio::Ui::Select as u32);
        } else {
            listsearch::pick_root(w, s.action, s.target.as_deref(), Some(k));
        }
        return;
    }
    let Some(am) = w.action_menu.as_mut() else { return };
    if turn {
        am.more = !open;
        // Folded again, the cursor is on a command that shows.
        if open && am.sel < am.items.len() && fold.is_some_and(|cells| am.sel + 1 >= cells) {
            am.sel = 0;
        }
        w.sounds.push(crate::audio::Ui::Select as u32);
        return;
    }
    if let Some(k) = arrow {
        am.sel = k;
        w.suggest_sel = None;
        combat::right(w);
    } else if let Some(k) = clicked {
        w.suggest_sel = None;
        w.action_click = Some(k);
    }
}
