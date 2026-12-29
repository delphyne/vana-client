//! The storage view's filter (ours, not retail): gear by the job that wears it, its slot and the level it needs, over
//! both panes. storage.rs keeps to the rows it lets through; the buttons are a line under the bags' tabs.

use super::super::World;
use super::kit::{self, Btn};
use crate::dat::items::Item;
use egui::{Key, Ui, vec2};

/// The slots offered: name and record bits (both ears, both rings).
const SLOTS: [(&str, u16); 14] = [
    ("Main", 0x1),
    ("Sub", 0x2),
    ("Range", 0x4),
    ("Ammo", 0x8),
    ("Head", 0x10),
    ("Body", 0x20),
    ("Hands", 0x40),
    ("Legs", 0x80),
    ("Feet", 0x100),
    ("Neck", 0x200),
    ("Waist", 0x400),
    ("Ear", 0x1800),
    ("Ring", 0x6000),
    ("Back", 0x8000),
];
/// The options of a choice stand in this many columns.
const COLS: usize = 8;

/// What is let through; the default is everything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// The job that can wear it (0: any).
    pub job: u8,
    /// `SLOTS`, from 1 (0: any).
    pub slot: u8,
    /// Its level is at or under ours in that job.
    pub level: bool,
}

/// The filter line's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Job,
    Slot,
    Level,
    Clear,
}

/// The filter line in use: a choice open under it, and the keyboard's cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    /// The button the keys are on, by its place.
    pub at: usize,
    /// The option they are on, with the button's choice open.
    pub option: Option<usize>,
}

/// What a key or a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The cursor only.
    Move(Focus),
    Set(Filter),
    /// Back to the lists.
    Leave,
}

impl Filter {
    pub fn on(&self) -> bool {
        *self != Filter::default()
    }

    /// Whether item `id` is let through, `level` being ours in the job looked at (None: not known, any level).
    /// Automaton parts carry slot bits of their own and are no one's gear.
    fn fits(&self, id: u16, it: &Item, level: Option<u8>) -> bool {
        !self.on()
            || it.slots != 0
                && !(0x2000..0x2200).contains(&id)
                && (self.job == 0 || it.jobs >> self.job & 1 != 0)
                && (self.slot == 0 || SLOTS.get(self.slot as usize - 1).is_some_and(|s| it.slots & s.1 != 0))
                && (!self.level || level.is_none_or(|l| it.level <= u16::from(l)))
    }

    /// `rows` without what the filter hides (`id` a row's item). An item with no record is hidden with the rest.
    pub fn keep<T>(&self, w: &World, mut rows: Vec<T>, id: impl Fn(&T) -> u16) -> Vec<T> {
        if let Some(info) = w.item_info.as_ref().filter(|_| self.on()) {
            let level = level(w, self.job);
            rows.retain(|r| info.peek(id(r)).is_some_and(|it| self.fits(id(r), &it, level)));
        }
        rows
    }

    fn stops(&self) -> &'static [Stop] {
        const ALL: [Stop; 4] = [Stop::Job, Stop::Slot, Stop::Level, Stop::Clear];
        if self.on() { &ALL } else { &ALL[..3] }
    }

    /// A button pressed: Job and Slot open their choice (or close it), the others act at once.
    fn press(self, at: usize, open: bool) -> Act {
        match self.stops().get(at) {
            Some(Stop::Job) => Act::Move(Focus { at, option: (!open).then_some(self.job as usize) }),
            Some(Stop::Slot) => Act::Move(Focus { at, option: (!open).then_some(self.slot as usize) }),
            Some(Stop::Level) => Act::Set(Filter { level: !self.level, ..self }),
            Some(Stop::Clear) => Act::Set(Filter::default()),
            None => Act::Leave,
        }
    }

    fn pick(self, stop: Stop, k: usize) -> Filter {
        match stop {
            Stop::Job => Filter { job: k as u8, ..self },
            Stop::Slot => Filter { slot: k as u8, ..self },
            _ => self,
        }
    }

    /// A key with the filter line in use; None where it does nothing here.
    pub fn key(self, f: Focus, key: Key) -> Option<Act> {
        let stops = self.stops();
        let at = f.at.min(stops.len() - 1);
        if let Some(k) = f.option {
            return match key {
                Key::Enter => Some(Act::Set(self.pick(stops[at], k))),
                Key::Escape => Some(Act::Move(Focus { at, option: None })),
                _ => step(options(stops[at]).len(), COLS, k, key).map(|k| Act::Move(Focus { at, option: Some(k) })),
            };
        }
        match key {
            Key::Enter => Some(self.press(at, false)),
            Key::Escape | Key::ArrowDown => Some(Act::Leave),
            Key::ArrowLeft | Key::ArrowRight => {
                step(stops.len(), stops.len(), at, key).map(|at| Act::Move(Focus { at, option: None }))
            }
            _ => None,
        }
    }
}

/// Our level in `job` (0: the main job): the main job's as the server last gave it, another's from the job list.
pub fn level(w: &World, job: u8) -> Option<u8> {
    match w.stats.as_ref().map(|s| s.main) {
        Some((main, level)) if job == 0 || job == main => Some(level),
        _ if job == 0 => None,
        _ => w.job_info.as_ref().and_then(|j| j.levels.get(job as usize).copied()),
    }
}

/// A choice's options, "Any" first.
fn options(stop: Stop) -> Vec<&'static str> {
    let names: Vec<&'static str> = match stop {
        Stop::Job => super::super::gm::JOBS.to_vec(),
        Stop::Slot => SLOTS.iter().map(|s| s.0).collect(),
        _ => return Vec::new(),
    };
    std::iter::once("Any").chain(names).collect()
}

/// An arrow over `n` cells in `cols` columns, read across: Up and Down to the line over or under (the top and the
/// bottom are neighbours; a short line's last cell), Left and Right on past a line's end.
fn step(n: usize, cols: usize, at: usize, key: Key) -> Option<usize> {
    let lines = n.div_ceil(cols.max(1)).max(1);
    let line = |l: usize| (l % lines * cols + at % cols).min(n.saturating_sub(1));
    let to = match key {
        Key::ArrowRight => (at + 1) % n,
        Key::ArrowLeft => (at + n - 1) % n,
        Key::ArrowDown => line(at / cols + 1),
        Key::ArrowUp => line(at / cols + lines - 1),
        _ => return None,
    };
    Some(to)
}

/// The filter line and the choice open under it; what a click did. `off` while a stack is being split.
pub fn draw(
    ui: &mut Ui,
    m: &super::Modern,
    f: Filter,
    focus: Option<Focus>,
    level: Option<u8>,
    off: bool,
) -> Option<Act> {
    let mut act = None;
    let open = focus.and_then(|x| x.option.map(|k| (x.at, k)));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("Filter").size(m.theme.small).color(m.theme.color("gold")));
        for (at, stop) in f.stops().iter().enumerate() {
            let (label, lit) = match stop {
                Stop::Job => (format!("Job: {}", options(*stop)[f.job as usize]), f.job != 0),
                Stop::Slot => (format!("Slot: {}", options(*stop)[f.slot as usize]), f.slot != 0),
                Stop::Level => (level.map_or("My level".to_string(), |l| format!("Up to Lv. {l}")), f.level),
                Stop::Clear => ("Clear".to_string(), false),
            };
            let s = Btn { lit, cursor: open.is_none() && focus.is_some_and(|x| x.at == at), off };
            if kit::clicked(&kit::button(ui, m, &label, 0.0, s), s) {
                act = Some(f.press(at, open.is_some_and(|o| o.0 == at)));
            }
        }
    });
    if let Some((at, cursor)) = open.filter(|_| !off)
        && let Some(&stop) = f.stops().get(at)
    {
        let held = if stop == Stop::Job { f.job } else { f.slot } as usize;
        let gap = 6.0;
        let width = (ui.available_width() - gap * (COLS - 1) as f32) / COLS as f32;
        ui.add_space(4.0);
        egui::Grid::new("storage filter").spacing(vec2(gap, gap)).show(ui, |ui| {
            for (k, label) in options(stop).into_iter().enumerate() {
                let s = Btn { lit: k == held, cursor: k == cursor, off: false };
                if kit::clicked(&kit::button(ui, m, label, width, s), s) {
                    act = Some(Act::Set(f.pick(stop, k)));
                }
                if k % COLS == COLS - 1 {
                    ui.end_row();
                }
            }
        });
    }
    act
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gear(jobs: &[u8], slots: u16, level: u16) -> Item {
        let mut it = Item::default();
        (it.jobs, it.slots, it.level) = (jobs.iter().map(|j| 1 << j).sum(), slots, level);
        it
    }

    #[test]
    fn each_part_narrows() {
        let any = Filter::default();
        let (ring, axe) = (gear(&[1, 13], 0x6000, 50), gear(&[1], 0x3, 75));
        let potion = Item::default();
        let ok = |f: Filter, it: &Item| f.fits(100, it, Some(60));
        assert!(!any.on() && ok(any, &ring) && ok(any, &potion));
        // Job: 13 (NIN) wears the ring alone; what is not gear is hidden by any part.
        let nin = Filter { job: 13, ..any };
        assert_eq!([&ring, &axe, &potion].map(|it| ok(nin, it)), [true, false, false]);
        // Slot: either ring bit, and a weapon for both hands under Main and Sub.
        let slot = |name: &str| Filter { slot: 1 + SLOTS.iter().position(|s| s.0 == name).unwrap() as u8, ..any };
        assert_eq!(["Ring", "Main", "Sub", "Back"].map(|s| ok(slot(s), &ring)), [true, false, false, false]);
        assert_eq!(["Ring", "Main", "Sub", "Back"].map(|s| ok(slot(s), &axe)), [false, true, true, false]);
        assert!(slot("Ring").fits(100, &gear(&[1], 0x4000, 1), None));
        // Level: at ours is let through, over it is not; without ours known every level is.
        let lv = Filter { level: true, ..any };
        assert_eq!([50, 60, 61].map(|l| ok(lv, &gear(&[1], 1, l))), [true, true, false]);
        assert!(lv.fits(100, &axe, None) && !lv.fits(100, &potion, None));
        // Together, and an automaton part.
        assert!(!ok(Filter { job: 1, level: true, ..any }, &axe));
        assert!(!lv.fits(0x2001, &gear(&[1], 1, 1), Some(60)));
    }

    #[test]
    fn the_slots_cover_every_bit_once() {
        assert_eq!(SLOTS.iter().map(|s| u32::from(s.1)).sum::<u32>(), 0xffff);
    }

    #[test]
    fn arrows_go_by_the_screen() {
        use Key::{ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U};
        // 0..7 / 8..15 / 16..22, the jobs' lines.
        let go = |at: usize| [U, D, L, R].map(|k| step(23, 8, at, k).unwrap());
        assert_eq!(go(9), [1, 17, 8, 10]);
        assert_eq!(go(0), [16, 8, 22, 1]);
        assert_eq!(go(7), [22, 15, 6, 8]);
        assert_eq!(go(22), [14, 6, 21, 0]);
        assert_eq!(step(23, 8, 0, Key::A), None);
    }

    #[test]
    fn keys_open_pick_and_leave() {
        let f = Filter::default();
        let at = |at: usize, option: Option<usize>| Focus { at, option };
        // Job opens on the one held, Right is WAR, Enter takes it.
        assert_eq!(f.key(at(0, None), Key::Enter), Some(Act::Move(at(0, Some(0)))));
        assert_eq!(f.key(at(0, Some(0)), Key::ArrowRight), Some(Act::Move(at(0, Some(1)))));
        let war = Filter { job: 1, ..f };
        assert_eq!(f.key(at(0, Some(1)), Key::Enter), Some(Act::Set(war)));
        // Escape closes the choice, then leaves; Down leaves.
        assert_eq!(f.key(at(1, Some(3)), Key::Escape), Some(Act::Move(at(1, None))));
        assert_eq!([Key::Escape, Key::ArrowDown].map(|k| f.key(at(1, None), k)), [Some(Act::Leave); 2]);
        // Clear is there only with a filter on, and a cursor left on its place is held to the line.
        assert_eq!(f.key(at(2, None), Key::ArrowRight), Some(Act::Move(at(0, None))));
        assert_eq!(war.key(at(2, None), Key::ArrowRight), Some(Act::Move(at(3, None))));
        assert_eq!(war.key(at(3, None), Key::Enter), Some(Act::Set(f)));
        assert_eq!(f.key(at(3, None), Key::Enter), Some(Act::Set(Filter { level: true, ..f })));
        // A click on the open button closes its choice.
        assert_eq!(f.press(0, true), Act::Move(at(0, None)));
    }
}
