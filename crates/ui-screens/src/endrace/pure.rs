//! Wipeout Pure's end-of-race screens: the `Race End *` chain nested under
//! `EndRace BoxArea` in `InGame_Definition.xml`, on the PSP's 480x272 grid
//! (`docs/formats/pure-campaign.md`, "After a race").
//!
//! The disc authors each page's frame, headings and the positions of its rows; the engine
//! fills the rows (`Line 1 Root`, `Line 1`, `Line 1 Ext`, ...) and the `Proceed Menu`, which
//! authors no entries. Which pages a race passes through, and what each menu offers, is
//! [`Plan`]: the file's `SkipTarget` order with the per-mode skips, **chosen where the
//! original's code was not read** (named at each choice below).

use oag_tables::race_campaign::Medal;
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;
use oag_ui::pointer::{Pointer, contains};
use oag_ui::screen::argb_to_rgba;

use super::Layout;
use super::draw::font_line_height;

pub mod reveal;

/// The screen that frames every page: a tinted panel with a rule above and below.
pub const BOX_AREA: &str = "EndRace BoxArea";

/// Where the outcome word (`Race Complete`, `Ship Destroyed`) stands on the first page: on
/// the title's line, clear of the lap table. **Chosen**: the disc authors no widget for it.
const OUTCOME_AT: [f32; 2] = [150.0, 20.0];

/// The panel's tint ends where its viewport does (`y = 10`, `height = 252`).
const PANEL_TOP: f32 = 10.0;
const PANEL_BOTTOM: f32 = 262.0;

/// One page of the chain, in the file's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    /// `Race End Results`: the lap table and the trophy.
    Results,
    /// `Race End Zone Results`: Zone's own table.
    ZoneResults,
    /// `Race End All Player Results`: the whole field's total and fastest lap.
    AllPlayers,
    /// `Race End Race Standing`: this leg's order and the points it paid.
    RaceStanding,
    /// `Race End Tournament Standing`: the running totals.
    TournamentStanding,
    /// `Race End End Tournament`: the series' medal.
    EndTournament,
    /// `Race End Save`: the autosave notice.
    Save,
    /// `Race End Proceed`: where to go next.
    Proceed,
}

impl Page {
    /// Every page, in the file's order.
    pub const ALL: [Self; 8] = [
        Self::Results,
        Self::ZoneResults,
        Self::AllPlayers,
        Self::RaceStanding,
        Self::TournamentStanding,
        Self::EndTournament,
        Self::Save,
        Self::Proceed,
    ];

    /// The screen's name in `InGame_Definition.xml`.
    #[must_use]
    pub const fn screen(self) -> &'static str {
        match self {
            Self::Results => "Race End Results",
            Self::ZoneResults => "Race End Zone Results",
            Self::AllPlayers => "Race End All Player Results",
            Self::RaceStanding => "Race End Race Standing",
            Self::TournamentStanding => "Race End Tournament Standing",
            Self::EndTournament => "Race End End Tournament",
            Self::Save => "Race End Save",
            Self::Proceed => "Race End Proceed",
        }
    }
}

/// A row of the `Proceed Menu`, by the disc's own string id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    ReturnToMainMenu,
    RaceAgain,
    NextRace,
    QuitTournament,
}

impl Choice {
    /// The string id the row is worded by.
    #[must_use]
    pub const fn idstring(self) -> &'static str {
        match self {
            Self::ReturnToMainMenu => "Return to Main Menu",
            Self::RaceAgain => "Race again",
            Self::NextRace => "Next Race",
            Self::QuitTournament => "Quit Tournament",
        }
    }
}

/// Where a Tournament stands when its leg ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leg {
    /// Another leg follows: the standings offer `Next Race` and `Quit Tournament`.
    HasNext,
    /// The series is over: the standings lead to `End Tournament` and the proceed menu.
    Last,
}

/// What kind of race ended, which is what picks the pages and the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// A Zone run: its own results table stands in for the lap table.
    pub zone: bool,
    /// More than one craft raced, so the field's table has something to list.
    pub field: bool,
    /// A leg of a Tournament, and whether it is the last.
    pub tournament: Option<Leg>,
}

impl Plan {
    /// The pages the race passes, in order. `Race Standing` and `Tournament Standing` are a
    /// Tournament's, `End Tournament` the last leg's; the field's table follows the results
    /// wherever craft raced each other; `Proceed` closes every race (`Save` is not shown: progress persists on its own) (`Race End Save Ghost` is left out: this build
    /// keeps no ghost to save on Pure). **Chosen, not measured**: the original's per-mode
    /// `SkipTarget` choice is code that was not read.
    #[must_use]
    pub fn pages(&self) -> Vec<Page> {
        let mut pages = vec![if self.zone {
            Page::ZoneResults
        } else {
            Page::Results
        }];
        if self.field {
            pages.push(Page::AllPlayers);
        }
        if self.tournament.is_some() {
            pages.push(Page::RaceStanding);
            pages.push(Page::TournamentStanding);
        }
        if self.tournament == Some(Leg::Last) {
            pages.push(Page::EndTournament);
        }
        pages.push(Page::Proceed);
        pages
    }

    /// The rows of the `Proceed` menu, first selected, the only page that leads into `Load Next
    /// Race` (`To Next Race`). A Tournament leg with a leg to go offers `Next Race` and `Quit
    /// Tournament` (`docs/formats/pure-campaign.md`, "After a race"); a Single Race offers `Return To Main
    /// Menu`, `Race Again` and `Next Race`; the series' last leg only `Return To Main Menu`
    /// (**chosen**: a finished series has no race to repeat).
    #[must_use]
    pub fn choices(&self) -> Vec<Choice> {
        match self.tournament {
            Some(Leg::HasNext) => vec![Choice::NextRace, Choice::QuitTournament],
            Some(Leg::Last) => vec![Choice::ReturnToMainMenu],
            None => vec![
                Choice::ReturnToMainMenu,
                Choice::RaceAgain,
                Choice::NextRace,
            ],
        }
    }
}

/// One row of a page's table: the cells the screen places at `Line N Root`, `Line N`,
/// `Line N Time` and `Line N Ext` (`Right` or `Pos`, whichever the page authors last).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub root: String,
    pub value: String,
    pub time: String,
    pub extra: String,
}

/// Everything a finished race tells the pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub plan: Plan,
    /// The string id of the outcome word (`Race Complete`, `Ship Destroyed`, ...), drawn above
    /// the proceed menu.
    pub outcome: Option<&'static str>,
    /// `Results`' lap rows, at most five, and its `Total` row.
    pub laps: Vec<Row>,
    pub total: Option<Row>,
    /// `Zone Results`' rows.
    pub zone: Vec<Row>,
    /// `All Player Results`' rows (name, total time, fastest lap).
    pub field: Vec<Row>,
    /// `Race Standing`'s rows (team, time, points paid).
    pub race_standing: Vec<Row>,
    /// `Tournament Standing`'s rows (team, running points).
    pub tournament_standing: Vec<Row>,
    /// The trophy and the words on `Results` and `End Tournament`.
    pub medal: Option<Medal>,
    /// `Race Standing`'s `Progress` line, which the disc authors with the page's own title:
    /// the leg and the legs (**chosen**: `1/4`).
    pub progress: Option<String>,
}

/// Ticks after the finish before a confirm may turn a page. **Chosen, not measured**: a
/// throttle held across the line must not dismiss a page the player has not seen.
pub const CONFIRM_AFTER_TICKS: u32 = 60;

/// The circuit `Next Race` runs after a Single Race: the one after `current` in `circuits`, the
/// CIRCUIT row's list, wrapping; the first where `current` is not listed. **Chosen, not
/// measured**: what the original's row launches was not read.
#[must_use]
pub fn next_circuit<'a>(circuits: &'a [String], current: Option<&str>) -> Option<&'a String> {
    circuits
        .iter()
        .position(|entry| Some(entry.as_str()) == current)
        .and_then(|index| circuits.get(index + 1))
        .or_else(|| circuits.first())
}

impl Model {
    /// Retakes the tables that list the field from `fresh`, a model of a newer board: a craft
    /// that crossed after the player now has its time.
    pub fn take_field(&mut self, fresh: Model) {
        self.field = fresh.field;
        self.race_standing = fresh.race_standing;
    }
}

/// Where the player is in the chain, and the menu's cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pages: Vec<Page>,
    at: usize,
    menu: Vec<Choice>,
    cursor: usize,
}

/// A press the flow reads, already separated from the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Confirm,
}

impl Flow {
    #[must_use]
    pub fn new(plan: &Plan) -> Self {
        Self {
            pages: plan.pages(),
            at: 0,
            menu: plan.choices(),
            cursor: 0,
        }
    }

    #[must_use]
    pub fn page(&self) -> Page {
        self.pages[self.at]
    }

    /// Whether the page up is the one with the menu.
    #[must_use]
    pub fn on_menu(&self) -> bool {
        self.at + 1 == self.pages.len()
    }

    #[must_use]
    pub fn choices(&self) -> &[Choice] {
        &self.menu
    }

    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Selects row `index` of the menu, when the menu is up.
    pub fn select(&mut self, index: usize) {
        if self.on_menu() && index < self.menu.len() {
            self.cursor = index;
        }
    }

    /// One press. A confirm on a page with no menu turns to the next page; on the menu it
    /// answers the selected row. The cursor wraps.
    pub fn press(&mut self, press: Press) -> Option<Choice> {
        match press {
            Press::Up | Press::Down if self.on_menu() && !self.menu.is_empty() => {
                let count = self.menu.len();
                self.cursor = match press {
                    Press::Up => (self.cursor + count - 1) % count,
                    _ => (self.cursor + 1) % count,
                };
                None
            }
            Press::Up | Press::Down => None,
            Press::Confirm if self.on_menu() => self.menu.get(self.cursor).copied(),
            Press::Confirm => {
                self.at += 1;
                None
            }
        }
    }
}

/// The text a row's widget shows, off `model`, by widget name; `None` where the engine has
/// nothing to say (the widget stays blank). A page's columns are `Line N Root` (the place or
/// label), `Line N` (the value), `Line N Time` and then the last of `Ext`, `Right` or `Pos`.
fn cell(model: &Model, page: Page, name: &str) -> Option<String> {
    if name == "Progress" {
        return model.progress.clone();
    }
    let rows: &[Row] = match page {
        Page::Results => &model.laps,
        Page::ZoneResults => &model.zone,
        Page::AllPlayers => &model.field,
        Page::RaceStanding => &model.race_standing,
        Page::TournamentStanding => &model.tournament_standing,
        _ => return None,
    };
    let (row, kind) = if let Some(rest) = name.strip_prefix("Total") {
        (model.total.as_ref()?, rest.trim())
    } else {
        let rest = name.strip_prefix("Line ")?;
        let (digits, kind) = rest.split_once(' ').unwrap_or((rest, ""));
        let index: usize = digits.parse().ok()?;
        (rows.get(index.checked_sub(1)?)?, kind)
    };
    let text = match kind {
        "Root" => &row.root,
        "" => &row.value,
        "Time" => &row.time,
        "Ext" | "Right" | "Pos" => &row.extra,
        _ => return None,
    };
    (!text.is_empty()).then(|| text.clone())
}

/// Widgets the engine never draws: tag entry (Pure keeps no hi-score tag here), the debug
/// line, the multiplayer sync notice, the ghost screens' leftovers.
fn skipped(page: Page, name: Option<&str>) -> bool {
    let Some(name) = name else { return false };
    matches!(name, "Enter Tag" | "DebugInfo" | "SyncMessage")
        || (page == Page::Save && name != "Profile" && name != "ProceedMessage")
        || (page == Page::EndTournament && matches!(name, "Congratulations" | "Medal"))
}

/// The face a widget's `font` is drawn at: `InGame` and `Stats` are the `small` face on Pure
/// (`LTe50325.fnt` is not loaded, so the menu face scaled stands in, as the chain's help line
/// does), `Default` the `default` one.
fn face(layout: &Layout, font: &str) -> f32 {
    match font.to_ascii_lowercase().as_str() {
        "default" => layout.faces.default,
        "small" | "ingame" | "stats" => layout.faces.small,
        _ => 1.0,
    }
}

fn text_draw(text: &oag_ui::screen::Text, content: &str, layout: &Layout) -> Draw {
    Draw::Text {
        x: text.x * layout.scale[0],
        y: text.y * layout.scale[1],
        scale: text.scale * face(layout, &text.font),
        color: argb_to_rgba(text.color),
        border: None,
        align: match text.align.to_ascii_lowercase().as_str() {
            "right" => Align::Right,
            "centre" | "center" => Align::Centre,
            _ => Align::Left,
        },
        text: content.to_string(),
        wrap_width: text.wrap_width,
    }
}

/// The page's draw list in 480x272 layout space scaled by [`Layout::scale`]: the box, the page's
/// own rules and headings, the model's rows and, on the menu page, the menu.
///
/// `box_area` is the `EndRace BoxArea` layout. The trophy is a 3D pass the caller draws.
#[must_use]
pub fn draw_list(
    model: &Model,
    flow: &Flow,
    box_area: &Layout,
    layout: &Layout,
    strings: &StringTable,
) -> Vec<Draw> {
    let page = flow.page();
    let mut out = Vec::new();
    let scale = layout.scale;
    let fill = |x: f32, y: f32, width: f32, height: f32, color: u32| Draw::Fill {
        rect: [
            x * scale[0],
            y * scale[1],
            width * scale[0],
            height * scale[1],
        ],
        color: argb_to_rgba(color),
    };
    for (index, panel) in box_area.screen.fills.iter().enumerate() {
        let (width, height) = (panel.width.unwrap_or(480.0), panel.height.unwrap_or(272.0));
        if index == 0 {
            let top = panel.y.max(PANEL_TOP);
            let bottom = (panel.y + height).min(PANEL_BOTTOM);
            out.push(fill(panel.x, top, width, bottom - top, panel.color));
        } else {
            out.push(fill(panel.x, panel.y, width, height, panel.color));
        }
    }
    // Without a medal the square goes with its cup.
    for rule in layout
        .screen
        .fills
        .iter()
        .filter(|rule| model.medal.is_some() || rule.group.as_deref() != Some(MEDAL_BRACKETS))
    {
        out.push(fill(
            rule.x,
            rule.y,
            rule.width.unwrap_or(480.0),
            rule.height.unwrap_or(272.0),
            rule.color,
        ));
    }
    for text in &layout.screen.texts {
        if skipped(page, text.name.as_deref()) {
            continue;
        }
        let words = text
            .name
            .as_deref()
            .and_then(|name| cell(model, page, name))
            .or_else(|| text.string.clone());
        if let Some(words) = words {
            let mut draw = text_draw(text, &words, layout);
            if page == Page::AllPlayers
                && let Draw::Text { x, .. } = &mut draw
            {
                *x = column_x(text.x, layout);
            }
            out.push(draw);
        }
    }
    if page == Page::EndTournament {
        out.extend(end_tournament_words(model, layout, strings));
    }
    if matches!(page, Page::Results | Page::ZoneResults)
        && let Some(outcome) = model.outcome
    {
        out.push(Draw::Text {
            x: OUTCOME_AT[0] * scale[0],
            y: OUTCOME_AT[1] * scale[1],
            scale: face(layout, "InGame"),
            color: [1.0; 4],
            border: None,
            align: Align::Left,
            text: strings.get_or_id(outcome).to_string(),
            wrap_width: None,
        });
    }
    if flow.on_menu() {
        out.extend(menu_draw(flow, layout, strings));
    }
    out
}

/// Where `All Player Results` draws its team names, on the authored grid.
const NAME_COLUMN: f32 = 20.0;

/// What every other column of that page moves right by. The menu face that stands in for
/// `LTe50325.fnt` is wide enough that `AG SYSTEMS` reaches the time column at 90. Chosen, not
/// measured.
const COLUMN_SHIFT: f32 = 8.0;

/// Where a text of `All Player Results` stands, in layout space.
fn column_x(x: f32, layout: &Layout) -> f32 {
    let shift = if x > NAME_COLUMN { COLUMN_SHIFT } else { 0.0 };
    (x + shift) * layout.scale[0]
}

/// `End Tournament`'s `Congratulations` and `Medal` lines, whose three widgets all carry the same
/// idstring on the disc and are filled by code (**chosen**: `Congratulations`, then the medal's
/// own award string, `No Medal Awarded` without one).
fn end_tournament_words(model: &Model, layout: &Layout, strings: &StringTable) -> Vec<Draw> {
    let medal = match model.medal {
        Some(Medal::Gold) => "Gold Medal Awarded",
        Some(Medal::Silver) => "Silver Medal Awarded",
        Some(Medal::Bronze) => "Bronze Medal Awarded",
        Some(_) | None => "No Medal Awarded",
    };
    ["Congratulations", "Medal"]
        .into_iter()
        .zip(["Congratulations", medal])
        .filter_map(|(name, id)| {
            let text = layout
                .screen
                .texts
                .iter()
                .find(|text| text.name.as_deref() == Some(name))?;
            Some(text_draw(text, strings.get_or_id(id), layout))
        })
        .collect()
}

/// The rows of the menu: the widget's own `x`/`y` and face, a line of the face apart. The
/// selected row is white, the rest the widget's own colour.
fn menu_draw(flow: &Flow, layout: &Layout, strings: &StringTable) -> Vec<Draw> {
    let Some(menu) = layout.screen.menu.as_ref() else {
        return Vec::new();
    };
    flow.choices()
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let selected = index == flow.cursor();
            let mut color = argb_to_rgba(menu.color);
            if selected {
                color = [1.0; 4];
            } else {
                color[3] *= 0.6;
            }
            Draw::Text {
                x: menu.x * layout.scale[0],
                y: (menu.y + index as f32 * font_line_height(&menu.font)) * layout.scale[1],
                scale: menu.scale * face(layout, &menu.font),
                color,
                border: None,
                align: match menu.align.to_ascii_lowercase().as_str() {
                    "right" => Align::Right,
                    "left" => Align::Left,
                    _ => Align::Centre,
                },
                text: strings.get_or_id(choice.idstring()).to_string(),
                wrap_width: None,
            }
        })
        .collect()
}

/// One menu row's rect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub index: usize,
    pub rect: [f32; 4],
}

/// The menu rows' pointer targets, a row of the face tall and 220 grid units wide (the width
/// of the rules above and below the menu on `Race End Proceed`; **chosen** for the standings'
/// menu, which authors no such rules).
#[must_use]
pub fn targets(flow: &Flow, layout: &Layout) -> Vec<Target> {
    let Some(menu) = layout.screen.menu.as_ref().filter(|_| flow.on_menu()) else {
        return Vec::new();
    };
    let height = font_line_height(&menu.font);
    let width = 220.0;
    (0..flow.choices().len())
        .map(|index| Target {
            index,
            rect: [
                (menu.x - width / 2.0) * layout.scale[0],
                (menu.y + index as f32 * height) * layout.scale[1],
                width * layout.scale[0],
                height * layout.scale[1],
            ],
        })
        .collect()
}

/// What a tick of pointer input does to the flow: a hover on a row selects it, a click on the
/// selected row answers it, a click elsewhere turns a page; on a page with no menu any click
/// turns the page.
pub fn pointer(flow: &mut Flow, pointer: &Pointer, targets: &[Target]) -> Option<Choice> {
    if pointer.is_idle() {
        return None;
    }
    let hit = pointer.at.and_then(|at| {
        targets
            .iter()
            .copied()
            .find(|target| contains(target.rect, at))
    });
    let was = flow.cursor();
    if pointer.moved
        && let Some(target) = hit
    {
        flow.select(target.index);
    }
    if pointer.clicked {
        if flow.on_menu() {
            if let Some(target) = hit {
                if target.index == was {
                    return flow.press(Press::Confirm);
                }
                flow.select(target.index);
            }
        } else {
            return flow.press(Press::Confirm);
        }
    }
    None
}

/// The widget the trophy's blue corner brackets are nested under.
const MEDAL_BRACKETS: &str = "MedalBrackets";

/// Whether the page carries the trophy the caller draws as a 3D pass.
#[must_use]
pub fn shows_trophy(page: Page) -> bool {
    matches!(
        page,
        Page::Results | Page::ZoneResults | Page::EndTournament
    )
}

/// Ticks a page is up before its cup shows: the `TrophyPanel` models' authored `Delay="1.4"`.
pub const TROPHY_DELAY_TICKS: u32 = 84;

/// Ticks of one turn of the cup about its vertical axis, 2.1 s
/// (`docs/formats/pure-campaign.md`, "The cup on the results page").
pub const TROPHY_TURN_TICKS: u32 = 126;

/// The vertical field of view, radians, the cup's `<Mode3D>` draws with: 65 degrees, off the
/// projection matrix of the original's own frame (`docs/formats/pure-campaign.md`, "The cup on
/// the results page").
pub const TROPHY_FOV_Y: f32 = 1.134_464;

/// The cup as one frame draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrophyPose {
    /// The page's own `<Mode3D>` placement, turned.
    pub model: oag_ui::screen::Model,
    /// Seconds into the model's own draw-in, which holds once it is over.
    pub seconds: f32,
    /// The camera's vertical field of view, radians.
    pub fov_y: f32,
}

/// Where `medal`'s cup stands on a page `ticks` old. `None` on a page with no cup and while
/// the cup has not yet shown.
#[must_use]
pub fn trophy_pose(page: Page, medal: Medal, ticks: u32, layout: &Layout) -> Option<TrophyPose> {
    if !shows_trophy(page) || ticks < TROPHY_DELAY_TICKS {
        return None;
    }
    let name = match medal {
        Medal::Gold => "gold_trophy",
        Medal::Silver => "silver_trophy",
        Medal::Bronze => "bronze_trophy",
        _ => return None,
    };
    let mut model = layout
        .screen
        .models
        .iter()
        .find(|placed| placed.name.as_deref() == Some(name))?
        .model
        .clone();
    let shown = ticks - TROPHY_DELAY_TICKS;
    #[expect(clippy::cast_precision_loss, reason = "a few hundred ticks")]
    let (turns, seconds) = (
        (shown % TROPHY_TURN_TICKS) as f32 / TROPHY_TURN_TICKS as f32,
        shown as f32 / 60.0,
    );
    model.rotation[1] += turns * std::f32::consts::TAU;
    Some(TrophyPose {
        model,
        seconds,
        fov_y: TROPHY_FOV_Y,
    })
}

/// The words of a draw list, in order.
#[must_use]
pub fn words(list: &[Draw]) -> Vec<&str> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
