//! Where the arrow keys (a controller's pad) go in the battle menu and the main menu (ours, not retail): by the cells
//! as they stand on the screen, and in columns nothing opens but by Enter or a click. The suggestions, the commands and the cell that folds them are lines of one grid, whatever columns a
//! skin gives each (`ui.skin.panel("combat", ...)`). With one column the walk is the list's own, up and down. The main menu (command.rs) has
//! commands alone, under the row that goes back in a category.

use super::{column_span, menu_fold};
use egui::Key;

/// What the cursor can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// A row over the commands: a suggestion, or the main menu's row that goes back.
    Suggestion(usize),
    Command(usize),
    /// The cell that opens the folded commands, or folds them again (More, Less). `ActionMenu::sel` is the number of
    /// commands there.
    Fold,
}

/// The menu as it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub suggestions: usize,
    /// The columns the suggestions stand in, read across.
    pub across: usize,
    pub commands: usize,
    /// The columns the commands stand in, each filled downward (`column_span`), and the rows that show (0: all).
    pub columns: usize,
    pub rows: usize,
    /// The folded commands are open.
    pub more: bool,
}

impl Grid {
    /// The cells of commands that show while the rest are folded (`menu_fold`).
    pub fn fold(&self) -> Option<usize> {
        menu_fold(self.commands, self.columns, self.rows)
    }

    /// The folded commands show: opened, or the cursor `at` is on one of them.
    pub fn open(&self, at: Cell) -> bool {
        self.fold().is_none_or(|cells| self.more || matches!(at, Cell::Command(k) if k + 1 >= cells))
    }

    /// The lines from the top, each with the columns it is laid out in (a short one has fewer cells).
    fn lines(&self, open: bool) -> Vec<(usize, Vec<Cell>)> {
        let across = self.across.max(1);
        let suggestions: Vec<Cell> = (0..self.suggestions).map(Cell::Suggestion).collect();
        let mut lines: Vec<_> = suggestions.chunks(across).map(|c| (across, c.to_vec())).collect();
        let columns = self.columns.max(1);
        let mut block = |cells: &[Cell]| {
            for row in 0..cells.len().div_ceil(columns) {
                let line = (0..columns).map(|c| column_span(c, cells.len(), columns)).filter(|&(_, len)| row < len);
                lines.push((columns, line.map(|(from, _)| cells[from + row]).collect()));
            }
        };
        let mut commands: Vec<Cell> = (0..self.commands).map(Cell::Command).collect();
        match self.fold() {
            None => block(&commands),
            Some(cells) if open => {
                commands.push(Cell::Fold);
                block(&commands[..cells]);
                block(&commands[cells..]);
            }
            Some(cells) => {
                commands.truncate(cells - 1);
                commands.push(Cell::Fold);
                block(&commands);
            }
        }
        lines
    }

    /// The cell an arrow key goes to. Up and Down: the line over or under, the last and the first being neighbours, in
    /// the column the cursor is in (a short line's last cell). Left and Right: the cell beside, and past a line's end
    /// the line before's last or the next one's first. None where the key moves nothing: the menu is one line, or
    /// Left and Right with everything in one column, where Right is the row's own.
    pub fn step(&self, at: Cell, key: Key) -> Option<Cell> {
        let lines = self.lines(self.open(at));
        let (l, c) = lines.iter().enumerate().find_map(|(l, (_, x))| Some((l, x.iter().position(|&x| x == at)?)))?;
        let (columns, line) = &lines[l];
        let n = lines.len();
        let (over, under) = (&lines[(l + n - 1) % n], &lines[(l + 1) % n]);
        // Lines in other columns: the cell over or under this one's left edge.
        let level = |to: &(usize, Vec<Cell>)| to.1[(c * to.0 / columns).min(to.1.len() - 1)];
        let to = match key {
            Key::ArrowUp => level(over),
            Key::ArrowDown => level(under),
            Key::ArrowLeft | Key::ArrowRight if lines.iter().all(|&(columns, _)| columns < 2) => return None,
            Key::ArrowLeft if c > 0 => line[c - 1],
            Key::ArrowLeft => over.1[over.1.len() - 1],
            Key::ArrowRight => line.get(c + 1).copied().unwrap_or(under.1[0]),
            _ => return None,
        };
        (to != at).then_some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::Cell::{Command as C, Fold, Suggestion as S};
    use super::*;
    use Key::{ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U};

    fn grid(suggestions: usize, across: usize, commands: usize, columns: usize, rows: usize, more: bool) -> Grid {
        Grid { suggestions, across, commands, columns, rows, more }
    }

    #[test]
    fn keys_go_by_the_screen() {
        // S0 S1 / S2 / C0 C2 C4 / C1 C3 More.
        let g = grid(3, 2, 9, 3, 2, false);
        assert_eq!([U, D, L, R].map(|k| g.step(C(2), k)), [Some(S(2)), Some(C(3)), Some(C(0)), Some(C(4))]);
        // The top and the bottom are neighbours.
        assert_eq!((g.step(S(0), U), g.step(S(1), U)), (Some(C(1)), Some(C(3))));
        assert_eq!((g.step(C(1), D), g.step(Fold, D)), (Some(S(0)), Some(S(1))));
        // Past a line's end: the next line's first, the line before's last.
        assert_eq!((g.step(S(1), R), g.step(S(2), R), g.step(C(4), R)), (Some(S(2)), Some(C(0)), Some(C(1))));
        assert_eq!((g.step(C(1), L), g.step(C(0), L), g.step(S(2), L)), (Some(C(4)), Some(S(2)), Some(S(1))));
        assert_eq!((g.step(Fold, R), g.step(S(0), L)), (Some(S(0)), Some(Fold)));
        // A short line takes the cursor at its last cell.
        assert_eq!(g.step(S(1), D), Some(S(2)));
    }

    #[test]
    fn open_commands_are_lines_too() {
        // C0 C2 C4 / C1 C3 C5 / C6 C8 Less / C7.
        let g = grid(0, 1, 9, 3, 2, true);
        assert_eq!((g.step(C(3), D), g.step(C(5), D), g.step(C(8), U)), (Some(C(8)), Some(Fold), Some(C(3))));
        assert_eq!((g.step(C(5), R), g.step(Fold, R), g.step(Fold, D)), (Some(C(6)), Some(C(7)), Some(C(7))));
        assert_eq!((g.step(C(7), D), g.step(C(4), U)), (Some(C(0)), Some(C(7))));
        // The cursor on a folded command shows them, opened or not.
        let shut = Grid { more: false, ..g };
        assert!(shut.open(C(5)) && shut.open(C(8)) && !shut.open(C(4)) && !shut.open(Fold));
        assert_eq!(shut.step(C(8), U), Some(C(3)));
    }

    /// Right then Left, and Left then Right, come back; Right alone goes through every cell.
    #[test]
    fn across_is_one_ring() {
        for (suggestions, across) in [(0, 1), (1, 1), (3, 1), (3, 2), (4, 4), (5, 4)] {
            for commands in 1..14 {
                for columns in 2..5 {
                    for (rows, more) in [(0, false), (1, false), (1, true), (2, false), (2, true)] {
                        let g = grid(suggestions, across, commands, columns, rows, more);
                        let cells: Vec<Cell> = g.lines(more).into_iter().flat_map(|l| l.1).collect();
                        let (mut at, mut seen) = (cells[0], Vec::new());
                        for _ in 0..cells.len() {
                            seen.push(at);
                            let Some(to) = g.step(at, R) else { break };
                            assert_eq!(g.step(to, L), Some(at), "{g:?}");
                            at = to;
                        }
                        assert_eq!(seen, cells, "{g:?}");
                    }
                }
            }
        }
    }

    /// The main menu's category in two columns, under the row that goes back.
    #[test]
    fn a_row_over_the_columns() {
        // Back / C0 C3 / C1 C4 / C2.
        let g = grid(1, 1, 5, 2, 0, false);
        assert_eq!([U, D, L, R].map(|k| g.step(C(3), k)), [Some(S(0)), Some(C(4)), Some(C(0)), Some(C(1))]);
        assert_eq!([U, D, L, R].map(|k| g.step(S(0), k)), [Some(C(2)), Some(C(0)), Some(C(2)), Some(C(0))]);
        assert_eq!((g.step(C(4), D), g.step(C(2), D), g.step(C(0), L)), (Some(C(2)), Some(S(0)), Some(S(0))));
    }

    /// With no skin: the suggestions and the commands are one list, and Left and Right are the row's own.
    #[test]
    fn one_column_is_the_list() {
        let g = grid(2, 1, 3, 1, 0, false);
        let ring = [S(0), S(1), C(0), C(1), C(2)];
        for (i, &at) in ring.iter().enumerate() {
            assert_eq!((g.step(at, D), g.step(at, U)), (Some(ring[(i + 1) % 5]), Some(ring[(i + 4) % 5])));
            assert_eq!((g.step(at, L), g.step(at, R)), (None, None));
        }
        assert_eq!((grid(0, 1, 0, 1, 0, false).step(C(0), D), grid(0, 1, 1, 1, 0, false).step(C(0), D)), (None, None));
        // One line of columns: nothing over or under it.
        assert_eq!(
            (grid(0, 1, 3, 3, 0, false).step(C(1), D), grid(0, 1, 3, 3, 0, false).step(C(2), R)),
            (None, Some(C(0)))
        );
    }
}
