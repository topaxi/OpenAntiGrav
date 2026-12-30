//! A tile's short pages, built from the menu tree every time they are asked for, so a row the
//! tree gains, loses or hides changes them by itself.

use oag_title::pause_menu::options_hub::HubSource;
use oag_ui::menu::{Entry, Menu, Page};

use super::{BASE, Hub};

/// Rows a short page holds: the space between the top of the content and the page controls.
const ROWS: usize = 6;
/// Rows that fit under two sliders.
const ROWS_UNDER_SLIDERS: usize = 2;
/// The content's left edge, width, first row's top, row height and row pitch.
pub(super) const CONTENT: [f32; 2] = [430.0, 510.0];
const TOP: f32 = 110.0;
const ROW_HEIGHT: f32 = 44.0;
const PITCH: f32 = 51.0;
const UNDER_SLIDERS: f32 = 320.0;
const STRIP_HEIGHT: f32 = 150.0;

const MUSIC_VOLUME: &str = "audio.music_volume";
const SFX_VOLUME: &str = "audio.sfx_volume";
const ORDER: &str = "audio.music_order";

/// What a control is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// One row of a page.
    Row,
    /// A volume row, drawn as a slider.
    Slider,
    /// The music order row, drawn as its two buttons.
    Order,
    /// SKIP TRACK, which is no row.
    Skip,
    /// A row drawn as pictures side by side.
    Strip,
}

/// One control of a short page.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub kind: Kind,
    /// The row in the sheet's page; `0` for [`Kind::Skip`].
    pub row: usize,
    pub rect: [f32; 4],
}

/// One short page of a tile.
#[derive(Debug, Clone, Default)]
pub(super) struct Sheet {
    /// Indices into the definition's pages, what stands above `options` while it is up.
    pub chain: Vec<usize>,
    /// The name between the arrows, where the tile's page is split into named ones.
    pub name: Option<String>,
    pub items: Vec<Item>,
    /// Whether this is AUDIO's first page, which carries the order buttons and SKIP TRACK.
    pub audio: bool,
    /// Whether this is a page a row of the tile opened, which back leaves for the tile's own.
    pub opened: bool,
}

fn page_at(menu: &Menu, id: &str) -> Option<usize> {
    menu.definition()
        .pages
        .iter()
        .position(|page| page.id == id)
}

fn is_back(entry: &Entry) -> bool {
    matches!(entry, Entry::Back { .. })
}

impl Hub {
    fn claimed_setting(&self, setting: &str) -> bool {
        self.screens
            .table
            .tiles
            .iter()
            .any(|tile| matches!(tile.source, HubSource::Setting(held) if held == setting))
    }

    fn claimed_page(&self, id: &str) -> bool {
        self.screens
            .table
            .tiles
            .iter()
            .any(|tile| matches!(tile.source, HubSource::Page(held) if held == id))
    }

    /// The rows of `page` a tile shows as its own: not BACK and not another tile's.
    fn rows_of(&self, menu: &Menu, page: &Page) -> Vec<usize> {
        page.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| !is_back(entry))
            .filter(|(_, entry)| entry.setting().is_none_or(|key| !self.claimed_setting(key)))
            .filter(|&(row, _)| {
                !self
                    .screens
                    .table
                    .hidden
                    .iter()
                    .any(|id| page.row_with_id(id) == Some(row))
            })
            .filter(|(_, entry)| match entry {
                Entry::Submenu { target, .. } => {
                    !self.claimed_page(&menu.definition().pages[*target].id)
                }
                _ => true,
            })
            .map(|(row, _)| row)
            .collect()
    }

    /// The short pages in the content column, in order: the tile's own, or those of the page
    /// one of its rows opened. Empty where this build has nothing for the tile.
    pub(super) fn sheets(&self, menu: &Menu, tile: usize) -> Vec<Sheet> {
        let own = self.tile_sheets(menu, tile);
        let chain = menu.chain_above(BASE);
        let under = own.iter().any(|sheet| sheet.chain.first() == chain.first());
        if !under || chain.len() < 2 || own.iter().any(|sheet| sheet.chain == chain) {
            return own;
        }
        let page = menu.page();
        let rows = self.rows_of(menu, page);
        let mut sheets = chunk(chain, Some(&page.title), &rows, ROWS);
        for sheet in &mut sheets {
            sheet.opened = true;
        }
        sheets
    }

    /// The main page's rows attached to the one that opens OPTIONS, the hidden ones left out.
    fn beside_options(&self, menu: &Menu) -> Vec<usize> {
        let definition = menu.definition();
        let root = &definition.pages[definition.root];
        let Some(options) = root.row_with_id(BASE) else {
            return Vec::new();
        };
        self.rows_of(menu, root)
            .into_iter()
            .filter(|&row| {
                row != options && root.is_attached(row) && root.family_of(row) == options
            })
            .collect()
    }

    fn tile_sheets(&self, menu: &Menu, tile: usize) -> Vec<Sheet> {
        let Some(tile) = self.screens.table.tiles.get(tile) else {
            return Vec::new();
        };
        let definition = menu.definition();
        let base = page_at(menu, BASE);
        match tile.source {
            HubSource::Setting(key) => definition
                .pages
                .iter()
                .enumerate()
                .find_map(|(page, held)| {
                    let row = held
                        .entries
                        .iter()
                        .position(|entry| entry.setting() == Some(key))?;
                    let chain = if Some(page) == base {
                        Vec::new()
                    } else {
                        vec![page]
                    };
                    Some(chunk(&chain, None, &[row], ROWS))
                })
                .unwrap_or_default(),
            HubSource::Page(id) => {
                let Some(at) = page_at(menu, id) else {
                    return Vec::new();
                };
                let page = &definition.pages[at];
                if id == "audio" {
                    return self.audio_sheets(menu, at);
                }
                let rows = self.rows_of(menu, page);
                let tabbed = !rows.is_empty()
                    && rows
                        .iter()
                        .all(|&row| matches!(page.entries[row], Entry::Submenu { .. }));
                let mut sheets = Vec::new();
                if tabbed {
                    for row in rows {
                        let Entry::Submenu { label, target } = &page.entries[row] else {
                            continue;
                        };
                        let inner = self.rows_of(menu, &definition.pages[*target]);
                        sheets.extend(chunk(&[at, *target], Some(label), &inner, ROWS));
                    }
                } else {
                    sheets = chunk(&[at], None, &rows, ROWS);
                }
                // What another source hung beside OPTIONS on the main page is GAME's last page.
                if id == "game" {
                    let loose = self.beside_options(menu);
                    if !loose.is_empty() {
                        for sheet in &mut sheets {
                            sheet.name = Some(page.title.clone());
                        }
                        sheets.extend(chunk(
                            &[definition.root],
                            self.screens.loose.as_ref(),
                            &loose,
                            ROWS,
                        ));
                    }
                }
                self.lay_strip(page, &mut sheets);
                sheets
            }
        }
    }

    /// Makes the strip's row a row of pictures and moves the rows after it below.
    fn lay_strip(&self, page: &Page, sheets: &mut [Sheet]) {
        for sheet in sheets {
            let mut y = TOP;
            for item in &mut sheet.items {
                let strip = page.entries.get(item.row).and_then(|entry| entry.setting())
                    == Some(self.screens.table.strip.setting);
                if strip {
                    item.kind = Kind::Strip;
                    item.rect = [CONTENT[0], y, CONTENT[1], STRIP_HEIGHT];
                    y += STRIP_HEIGHT + PITCH - ROW_HEIGHT;
                } else {
                    item.rect[1] = y;
                    y += PITCH;
                }
            }
        }
    }

    /// AUDIO: the disc's page (two sliders, SKIP TRACK, the order buttons), then every other
    /// row of the tree's page, its volumes as sliders.
    fn audio_sheets(&self, menu: &Menu, at: usize) -> Vec<Sheet> {
        let page = &menu.definition().pages[at];
        let row_of = |key: &str| {
            page.entries
                .iter()
                .position(|entry| entry.setting() == Some(key))
        };
        let mut first = Sheet {
            chain: vec![at],
            audio: true,
            ..Sheet::default()
        };
        let mut taken = Vec::new();
        for (key, name) in [(MUSIC_VOLUME, "Music Volume"), (SFX_VOLUME, "SFX Volume")] {
            if let (Some(row), Some(rect)) = (row_of(key), self.screens.audio_slider(name)) {
                first.items.push(Item {
                    kind: Kind::Slider,
                    row,
                    rect,
                });
                taken.push(row);
            }
        }
        if self.racing
            && let Some((rect, _)) = self.screens.audio_button("Music Skip")
        {
            first.items.push(Item {
                kind: Kind::Skip,
                row: 0,
                rect,
            });
        }
        if let (Some(row), Some((from, _)), Some((to, _))) = (
            row_of(ORDER),
            self.screens.audio_button("Music Sequential"),
            self.screens.audio_button("Music Random"),
        ) {
            first.items.push(Item {
                kind: Kind::Order,
                row,
                rect: [from[0], from[1], to[0] + to[2] - from[0], from[3]],
            });
            taken.push(row);
        }
        let mut sheets = vec![first];
        let rest: Vec<usize> = self
            .rows_of(menu, page)
            .into_iter()
            .filter(|row| !taken.contains(row))
            .collect();
        let (volumes, rows): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|&row| {
            page.entries[row]
                .setting()
                .is_some_and(|key| key.ends_with("_volume"))
        });
        let slots: Vec<[f32; 4]> = ["Music Volume", "SFX Volume"]
            .into_iter()
            .filter_map(|name| self.screens.audio_slider(name))
            .collect();
        let mut volumes = volumes.chunks(slots.len().max(1));
        let mut rows = rows.chunks(ROWS_UNDER_SLIDERS);
        loop {
            let (sliders, under) = (volumes.next(), rows.next());
            if sliders.is_none() && under.is_none() {
                break;
            }
            let mut sheet = Sheet {
                chain: vec![at],
                ..Sheet::default()
            };
            for (&row, &rect) in sliders.unwrap_or_default().iter().zip(&slots) {
                sheet.items.push(Item {
                    kind: Kind::Slider,
                    row,
                    rect,
                });
            }
            for (n, &row) in under.unwrap_or_default().iter().enumerate() {
                sheet
                    .items
                    .push(row_item(row, UNDER_SLIDERS + n as f32 * PITCH));
            }
            sheets.push(sheet);
        }
        sheets
    }
}

fn row_item(row: usize, y: f32) -> Item {
    Item {
        kind: Kind::Row,
        row,
        rect: [CONTENT[0], y, CONTENT[1], ROW_HEIGHT],
    }
}

fn chunk(chain: &[usize], name: Option<&String>, rows: &[usize], size: usize) -> Vec<Sheet> {
    rows.chunks(size)
        .map(|rows| Sheet {
            chain: chain.to_vec(),
            name: name.cloned(),
            items: rows
                .iter()
                .enumerate()
                .map(|(n, &row)| row_item(row, TOP + n as f32 * PITCH))
                .collect(),
            audio: false,
            opened: false,
        })
        .collect()
}
