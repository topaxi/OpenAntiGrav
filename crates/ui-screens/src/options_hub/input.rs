//! The hub's pad, keyboard, mouse and touch.
//!
//! **Chosen**, the disc's tiles answer touch only: the pad stands on the tiles or on the
//! content. CROSS or RIGHT off the last column goes into the content, CIRCLE comes back and
//! then leaves; UP and DOWN walk every control of the tile across its short pages, LEFT and
//! RIGHT step it, the shoulders turn the page.

use oag_core::buttons::{Button, Input};
use oag_ui::menu::nav::{Dir, Nav};
use oag_ui::menu::{Entry, Menu, MenuEvent};
use oag_ui::pointer::{Pointer, contains};

use super::draw::{ARROW_BACK, ARROW_FORWARD, TICK, dot_rect, tile_rect};
use super::sheets::{Item, Kind, Sheet};
use super::{BASE, Hub};

/// Tiles in a row of the grid.
const COLUMNS: usize = 3;

impl Hub {
    /// Whether the hub is what `menu` shows now. Adopts the tile of a page the tree is on the
    /// first time it is asked, and forgets where it was once OPTIONS is left.
    pub fn active(&mut self, menu: &mut Menu) -> bool {
        if !menu.is_within(BASE) {
            self.entered = false;
            return false;
        }
        let current = menu.page().id.clone();
        if self.listed(&current) {
            return false;
        }
        if !self.entered {
            // On OPTIONS itself the first tile; on a page of the tree (a rebuild), its tile.
            let tile = (0..self.screens.table.tiles.len())
                .filter(|_| current != BASE)
                .find(|&tile| {
                    self.sheets(menu, tile)
                        .iter()
                        .any(|sheet| self.page_of(menu, sheet) == current)
                });
            if current != BASE && tile.is_none() {
                return false;
            }
            self.entered = true;
            self.on_tiles = true;
            self.select(menu, tile.unwrap_or(0));
            return true;
        }
        self.sheets(menu, self.tile)
            .iter()
            .any(|sheet| self.page_of(menu, sheet) == menu.page().id)
    }

    /// Whether the page `id` keeps the menu's own look.
    fn listed(&self, id: &str) -> bool {
        self.screens.table.listed.contains(&id)
    }

    fn page_of(&self, menu: &Menu, sheet: &Sheet) -> String {
        sheet.chain.last().map_or_else(
            || BASE.to_string(),
            |&page| menu.definition().pages[page].id.clone(),
        )
    }

    fn select(&mut self, menu: &mut Menu, tile: usize) {
        menu.show_under(BASE, &[], 0);
        self.tile = tile;
        self.sheet = 0;
        self.item = 0;
        self.show(menu);
    }

    /// Puts the tree's page and cursor where the hub stands.
    fn show(&mut self, menu: &mut Menu) {
        let sheets = self.sheets(menu, self.tile);
        self.sheet = self.sheet.min(sheets.len().saturating_sub(1));
        let Some(sheet) = sheets.get(self.sheet) else {
            menu.show_under(BASE, &[], 0);
            return;
        };
        self.item = self.item.min(sheet.items.len().saturating_sub(1));
        let row = sheet.items.get(self.item).map_or(0, |item| item.row);
        menu.show_under(BASE, &sheet.chain, row);
    }

    pub(super) fn focused(&self, menu: &Menu) -> Option<Item> {
        self.sheets(menu, self.tile)
            .get(self.sheet)
            .and_then(|sheet| sheet.items.get(self.item).cloned())
    }

    fn turn(&mut self, menu: &mut Menu, step: isize) {
        let count = self.sheets(menu, self.tile).len();
        if count < 2 {
            return;
        }
        self.sheet = (self.sheet as isize + step).rem_euclid(count as isize) as usize;
        self.item = 0;
        self.show(menu);
        menu.note_nav(Nav::Moved(None));
    }

    /// UP and DOWN: the next control, on into the next short page.
    fn walk(&mut self, menu: &mut Menu, step: isize) {
        let sheets = self.sheets(menu, self.tile);
        let flat: Vec<(usize, usize)> = sheets
            .iter()
            .enumerate()
            .flat_map(|(s, sheet)| (0..sheet.items.len()).map(move |i| (s, i)))
            .collect();
        let Some(at) = flat
            .iter()
            .position(|&held| held == (self.sheet, self.item))
        else {
            return;
        };
        let next = (at as isize + step).rem_euclid(flat.len() as isize) as usize;
        (self.sheet, self.item) = flat[next];
        self.show(menu);
        menu.note_nav(Nav::Moved(Some(if step > 0 { Dir::Down } else { Dir::Up })));
    }

    fn move_tile(&mut self, menu: &mut Menu, dir: Dir) {
        let count = self.screens.table.tiles.len();
        let (column, tile) = (self.tile % COLUMNS, self.tile);
        let next = match dir {
            Dir::Left if column > 0 => tile - 1,
            Dir::Right if column + 1 < COLUMNS && tile + 1 < count => tile + 1,
            Dir::Up if tile >= COLUMNS => tile - COLUMNS,
            Dir::Down if tile + COLUMNS < count => tile + COLUMNS,
            Dir::Right => {
                self.enter_content(menu);
                return;
            }
            _ => return,
        };
        self.select(menu, next);
        menu.note_nav(Nav::Moved(Some(dir)));
    }

    fn enter_content(&mut self, menu: &mut Menu) {
        if self.focused(menu).is_some() {
            self.on_tiles = false;
            self.show(menu);
            menu.note_nav(Nav::Accept);
        }
    }

    /// Whether the content is a page a row opened.
    fn opened(&self, menu: &Menu) -> bool {
        self.sheets(menu, self.tile)
            .get(self.sheet)
            .is_some_and(|sheet| sheet.opened)
    }

    /// Back out of an opened page, onto the row that opened it.
    fn close(&mut self, menu: &mut Menu, out: &mut Vec<MenuEvent>) {
        let child = menu.chain_above(BASE).last().copied();
        out.extend(menu.back());
        let held = self.sheets(menu, self.tile);
        let at = held.iter().enumerate().find_map(|(s, sheet)| {
            sheet.items.iter().enumerate().find_map(|(i, item)| {
                matches!(
                    menu.page().entries.get(item.row),
                    Some(Entry::Submenu { target, .. }) if Some(*target) == child
                )
                .then_some((s, i))
            })
        });
        (self.sheet, self.item) = at.unwrap_or((0, 0));
        self.show(menu);
    }

    fn leave(&mut self, menu: &mut Menu, out: &mut Vec<MenuEvent>) {
        self.entered = false;
        out.extend(menu.leave(BASE));
    }

    fn confirm(&mut self, menu: &mut Menu, out: &mut Vec<MenuEvent>) {
        match self.focused(menu).map(|item| item.kind) {
            Some(Kind::Skip) => {
                out.push(MenuEvent::SkipSong);
                menu.note_nav(Nav::Accept);
            }
            Some(_) => {
                let before = menu.page().id.clone();
                out.extend(menu.confirm_row());
                if menu.page().id != before && menu.is_within(BASE) && !self.listed(&menu.page().id)
                {
                    (self.sheet, self.item) = (0, 0);
                    self.show(menu);
                }
            }
            None => {}
        }
    }

    /// Consumes a tick of presses; `back` is the button that leaves.
    pub fn update(&mut self, menu: &mut Menu, input: &mut Input, back: Button) -> Vec<MenuEvent> {
        let mut out = Vec::new();
        let up = input.take(Button::Up);
        let down = input.take(Button::Down);
        let left = input.take(Button::Left);
        let right = input.take(Button::Right);
        let previous = input.take(Button::L);
        let next = input.take(Button::R);
        let cross = input.take(Button::Cross);
        let square = input.take(Button::Square);
        let start = input.take(Button::Start);
        let back = input.take(back);
        if previous || next {
            self.turn(menu, if next { 1 } else { -1 });
        }
        if self.on_tiles {
            for (pressed, dir) in [
                (up, Dir::Up),
                (down, Dir::Down),
                (left, Dir::Left),
                (right, Dir::Right),
            ] {
                if pressed && self.on_tiles {
                    self.move_tile(menu, dir);
                }
            }
            if cross {
                self.enter_content(menu);
            }
            if back || start {
                self.leave(menu, &mut out);
            }
            return out;
        }
        if up || down {
            self.walk(menu, if down { 1 } else { -1 });
        }
        if left || right {
            let step = if right { 1 } else { -1 };
            match self.focused(menu).map(|item| item.kind) {
                // SKIP TRACK, SEQUENTIAL and RANDOM stand in one row: sideways walks it.
                Some(Kind::Skip) if right => self.walk(menu, 1),
                Some(Kind::Order) => match menu.set_row(usize::from(right)) {
                    Some(event) => out.push(event),
                    None if left => self.walk(menu, -1),
                    None => {}
                },
                Some(Kind::Skip) | None => {}
                Some(Kind::Strip) => {
                    if let Some(item) = self.focused(menu) {
                        let cells = self.strip_cells(menu, &item);
                        let at = cells.iter().position(|cell| cell.held).unwrap_or(0);
                        let next = at
                            .saturating_add_signed(step as isize)
                            .min(cells.len().saturating_sub(1));
                        if let Some(cell) = cells.get(next) {
                            out.extend(menu.set_row(cell.value));
                        }
                    }
                }
                Some(_) => out.extend(menu.step_row(step)),
            }
        }
        if cross {
            self.confirm(menu, &mut out);
        }
        if square {
            out.extend(menu.reset_focused());
        }
        if start {
            self.leave(menu, &mut out);
        } else if back && self.opened(menu) {
            self.close(menu, &mut out);
        } else if back {
            self.on_tiles = true;
            menu.note_nav(Nav::Decline);
        }
        out
    }

    /// Consumes a tick of pointer input, in the grid's units.
    pub fn pointer(&mut self, menu: &mut Menu, pointer: &Pointer) -> Vec<MenuEvent> {
        let mut out = Vec::new();
        if pointer.back {
            if self.opened(menu) {
                self.close(menu, &mut out);
            } else {
                self.leave(menu, &mut out);
            }
            return out;
        }
        let Some(at) = pointer.at else {
            return out;
        };
        let sheets = self.sheets(menu, self.tile);
        let over = sheets
            .get(self.sheet)
            .and_then(|sheet| sheet.items.iter().position(|item| contains(item.rect, at)));
        if let Some(item) = over.filter(|_| pointer.moved || pointer.clicked) {
            self.item = item;
            self.on_tiles = false;
            self.show(menu);
        }
        if !pointer.clicked {
            return out;
        }
        if let Some(tile) =
            (0..self.screens.table.tiles.len()).find(|&tile| contains(tile_rect(tile), at))
        {
            self.on_tiles = true;
            self.select(menu, tile);
            menu.note_nav(Nav::Accept);
        } else if contains(TICK, at) {
            self.leave(menu, &mut out);
        } else if let Some(page) = self.dot_at(&sheets, at) {
            self.turn(menu, page as isize - self.sheet as isize);
        } else if sheets.len() > 1 && contains(ARROW_BACK, at) {
            self.turn(menu, -1);
        } else if sheets.len() > 1 && contains(ARROW_FORWARD, at) {
            self.turn(menu, 1);
        } else if over.is_some() {
            self.click_item(menu, at, &mut out);
        }
        out
    }

    /// The page whose dot is under `at`, on a tile with more than one.
    fn dot_at(&self, sheets: &[Sheet], at: (f32, f32)) -> Option<usize> {
        let sheet = sheets.get(self.sheet).filter(|_| sheets.len() > 1)?;
        (0..sheets.len()).find(|&n| contains(dot_rect(sheet, n, sheets.len()), at))
    }

    fn click_item(&mut self, menu: &mut Menu, at: (f32, f32), out: &mut Vec<MenuEvent>) {
        let Some(item) = self.focused(menu) else {
            return;
        };
        let share = ((at.0 - item.rect[0]) / item.rect[2]).clamp(0.0, 1.0);
        match item.kind {
            Kind::Skip => self.confirm(menu, out),
            Kind::Strip => {
                let cells = self.strip_cells(menu, &item);
                let at = (share * cells.len() as f32) as usize;
                if let Some(cell) = cells.get(at.min(cells.len().saturating_sub(1))) {
                    out.extend(menu.set_row(cell.value));
                }
            }
            Kind::Order => out.extend(menu.set_row(usize::from(share >= 0.5))),
            Kind::Slider => {
                if let Some(nearest) = super::draw::nearest_value(menu, &item, share) {
                    out.extend(menu.set_row(nearest));
                }
            }
            // The left arrow of a row's value steps back; anywhere else is a confirm.
            Kind::Row if (0.5..0.75).contains(&share) => out.extend(menu.step_row(-1)),
            Kind::Row => {
                if let Some(Entry::Binding { button, .. }) = menu.page().entries.get(item.row) {
                    self.binding = Some(*button);
                } else {
                    self.confirm(menu, out);
                }
            }
        }
    }
}
