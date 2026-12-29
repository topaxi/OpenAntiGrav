//! The shell's menus: our own definition, not the disc's.
//!
//! Like [`frontend`](crate::frontend), this holds no GPU handles, opens no
//! files and reads no clock. It takes input in and emits [`MenuEvent`]s and a
//! list of [`Draw`](crate::frontend::Draw)s out, both of which are plain data;
//! `oag_game::render` rasterises the one and `oag_game::main` acts on the
//! other - see `docs/architecture/workspace-layout.md`.
//!
//! # Why this is not the front-end XML
//!
//! The disc's own `MainMenu_Definition.xml` describes the menus *Pulse* has, on
//! a PSP, for a player with a Memory Stick. This project needs the menus a PC
//! game has: input bindings, graphics settings, a window mode, things the
//! original had no reason to carry. Reproducing the disc's tree and then
//! bolting extra branches onto it would leave a structure that is neither
//! faithful nor ours, and every added entry would look like a recovered one.
//!
//! **The shape is ours; where it is drawn is not.** That split is
//! `docs/architecture/menus.md`'s one-liner - the tree is ours, the presentation
//! is the disc's - and it reaches further than a set of coordinates: Wipeout HD
//! lays its main menu out *horizontally*, so the same page is drawn as a column
//! on a PSP title and as a strip on that one. See [`rows`] and [`strip`], which
//! [`draw_list`] picks between.
//!
//! So the shape is ours and it is written down in [`assets/ui/menu.toml`],
//! which ships with the source rather than coming off a disc. **The main page
//! is the exception**: each title shows the top level its own disc authors
//! (`oag_title::Title::main_menu`) with our rows attached as a mod
//! ([`Definition::build`], ADR-0066); every other page is ours.
//!
//! [`assets/ui/menu.toml`]: https://github.com/topaxi/OpenAntiGrav/blob/main/assets/ui/menu.toml
//!
//! # The definition is flat, and that is deliberate
//!
//! Pages are a **list keyed by id**, and a `submenu` entry names a target id
//! rather than nesting a page inside itself. Three things fall out of that and
//! all three are worth the slightly less pretty file:
//!
//! - TOML past two levels of nesting is unpleasant to author by hand, and this
//!   file is meant to be edited by hand.
//! - "every target resolves, every action is known, every page is reachable"
//!   becomes one pass over a flat map, which is
//!   [`Definition::check`] and runs in CI.
//! - the back stack is a `Vec<usize>` of page indices, which cannot hold a
//!   dangling page and is trivial to assert on.
//!
//! # What a menu here cannot do
//!
//! It never reads or writes `crate::settings::Settings`. A `choice`
//! entry is seeded with its current value by whoever owns the setting and emits
//! [`MenuEvent::Changed`] when the player moves it; applying and persisting that
//! is the composition root's business. Keeping that seam is what lets every test
//! below run with no config directory, no disc and no window.

use oag_core::buttons::{Button, Input};

/// The menu tree this build ships with.
///
/// Embedded rather than read from disk so the binary works from anywhere, with
/// [`Definition::parse`] available for an override path - see `--menu`.
pub const BUILT_IN: &str = include_str!("../../../assets/ui/menu.toml");

/// The id of the page [`Definition::add_campaign_picker`] adds.
pub const CAMPAIGN_PICKER_PAGE: &str = "campaigns";
/// The id of that page's row for the disc's own campaign.
pub const ORIGINAL_CAMPAIGN_ROW: &str = "campaign-original";
/// The prefix of that page's row ids for a mod campaign; the key follows.
pub const CUSTOM_CAMPAIGN_ROW: &str = "campaign-custom:";
/// The id of that page's last row, which opens the campaign editor.
pub const CAMPAIGN_EDITOR_ROW: &str = "campaign-editor";

mod vocabulary;
pub use vocabulary::{Action, Query, QueryRef, ValueSource};
mod launch;
pub use launch::LaunchInputs;

/// What a race mode's row shows, out of the disc's own string table.
///
/// The front end has no short "Time Trial" string - checked across the whole
/// English table - but it does have an event *description* per mode, and each
/// one opens with the mode's name followed by a colon. So the name is the head
/// of `MSC_EVENT_*`, and taking it is a substring of shipped text rather than a
/// translation written here.
///
/// Falls back to [`oag_race::Mode::fallback_label`] when the table has no such
/// entry, and **also when the text does not look like a name**: no colon, or a
/// head long enough to be prose rather than a label. A localisation that
/// punctuates differently then reads a little plainer instead of putting a
/// paragraph in a menu row.
#[must_use]
pub fn mode_label(mode: oag_race::Mode, strings: &crate::language::StringTable) -> String {
    /// Longest a head can be and still be a name rather than a sentence.
    const MAX: usize = 24;

    strings
        .get(mode.string_id())
        .and_then(|text| text.split(':').next())
        .map(str::trim)
        .filter(|head| !head.is_empty() && head.chars().count() <= MAX)
        .unwrap_or(mode.fallback_label())
        .to_string()
}

/// The race modes in `modes` as rows, labelled from `strings`: the MODE row's list, `modes`
/// being what the title offers of them.
#[must_use]
pub fn mode_choices(
    strings: &crate::language::StringTable,
    modes: &[oag_race::Mode],
) -> Vec<Choice> {
    modes
        .iter()
        .map(|mode| Choice::labelled(mode.name(), mode_label(*mode, strings)))
        .collect()
}

/// The `HUD STYLE` skins of `title`, valued and shown by their own names, then
/// [`oag_title::hud::HUD_STYLE_OFF`] worded as `off`. Empty where the title lists no skin, which
/// is where the row is dropped. A skin `unlocked` refuses is absent from the list, as the
/// original's list builder leaves a locked entry out.
#[must_use]
pub fn hud_style_choices(
    title: &oag_title::Title,
    strings: &crate::language::StringTable,
    unlocked: impl Fn(&oag_title::HudSkin) -> bool,
) -> Vec<Choice> {
    if title.hud.skins.is_empty() {
        return Vec::new();
    }
    let off = value_words::word(strings, "off").unwrap_or_else(|| {
        let own = strings.get("OAG_DISPLAY_HUD_STYLE_OFF");
        own.unwrap_or("OFF").to_string()
    });
    title
        .hud
        .skins
        .iter()
        .filter(|skin| unlocked(skin))
        .map(|skin| match skin.label_id {
            Some(id) => Choice::labelled(skin.name, strings.get(id).unwrap_or(skin.name)),
            None => Choice::plain(skin.name),
        })
        .chain(std::iter::once(Choice::labelled(
            oag_title::hud::HUD_STYLE_OFF,
            off,
        )))
        .collect()
}

/// The values `title`'s SCREEN SIZE slider offers ([`oag_title::hud::SafeArea::values`]), as
/// percent text. Empty where the title has no such option.
#[must_use]
pub fn safe_area_choices(title: &oag_title::Title) -> Vec<Choice> {
    title
        .hud_art
        .safe_area
        .into_iter()
        .flat_map(|area| area.value.values())
        .map(|percent| Choice::plain(percent.to_string()))
        .collect()
}

/// `modes` with every mode that takes fewer than `people` people marked unusable, `reason`
/// saying why from the cap. A mode is still offered and the row can step onto it: it draws
/// dimmed with the reason under it ([`Menu::unavailable`]), the way an unusable two-title race option
/// does. A value that names no mode (a stored token from another build) is left alone.
#[must_use]
pub fn cap_modes(modes: &[Choice], people: usize, reason: impl Fn(usize) -> String) -> Vec<Choice> {
    modes
        .iter()
        .map(|choice| {
            let most = oag_race::Mode::from_name(&choice.value)
                .and_then(oag_race::Mode::max_people)
                .map(usize::from);
            match most {
                Some(most) if most < people => choice.clone().unusable(reason(most)),
                _ => choice.clone(),
            }
        })
        .collect()
}

/// One option on a `choice` row: what it stores, and what it shows.
///
/// Named for the row kind rather than for "option", which would shadow
/// `std::option::Option` everywhere this module returns one.
///
/// The two are the same thing for a list the definition spells out - `off`,
/// `4x` - and are **not** for a list that comes off a disc. A circuit stores
/// `16_Track`, which is a plugin id and stable, and shows "Talon's Junction
/// White", which is localised shipped content that only ever exists in memory.
/// Keeping them apart is what lets the menus name a track without this
/// repository containing its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// What the setting is set to.
    pub value: String,
    /// What the row draws.
    pub label: String,
    /// Why this option cannot be used, when it cannot. It is still offered and
    /// can be stepped onto, so a player sees it and why not; the row draws it
    /// dimmed with the reason in the note slot ([`Menu::unavailable`]).
    pub unavailable: Option<String>,
    /// The row standing on this option is switched off and drawn faded as a whole
    /// ([`Menu::is_off`]): the MODS list's OFF.
    pub off: bool,
}

impl Choice {
    /// An option whose stored value is also what it shows.
    #[must_use]
    pub fn plain(value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: value.clone(),
            value,
            unavailable: None,
            off: false,
        }
    }

    /// An option that stores one thing and shows another.
    #[must_use]
    pub fn labelled(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            unavailable: None,
            off: false,
        }
    }

    /// This option marked as one that switches its row off.
    #[must_use]
    pub fn switching_off(mut self) -> Self {
        self.off = true;
        self
    }

    /// This option marked unusable, for `reason`.
    #[must_use]
    pub fn unusable(mut self, reason: impl Into<String>) -> Self {
        self.unavailable = Some(reason.into());
        self
    }
}

/// What a setting a menu can move is worth.
///
/// Deliberately narrow: a menu is a list of rows, so anything it can edit has
/// to be expressible as one of a small number of choices or a switch. A number
/// that wants a slider is not representable and should not be bolted on here
/// without deciding what a slider *is* on a control pad first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// One of an entry's declared `values`.
    Text(String),
    /// A switch.
    Flag(bool),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Flag(true) => f.write_str("ON"),
            Self::Flag(false) => f.write_str("OFF"),
        }
    }
}

/// "This row is inert while *that* row holds *this* value."
///
/// Named rather than a bare setting name because the interesting cases are not
/// boolean. VSYNC has three values and only the middle one - classic `Fifo` -
/// makes a frame limit meaningless: `Immediate` and `Mailbox` both leave the
/// loop free to run ahead, so the limiter is live under either. A condition
/// that could only say "while that toggle is on" would have got that wrong in
/// the one place it is used.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    /// The settings key of the row that decides.
    pub setting: String,
    /// The values that row may hold for this condition to hold - **any one of
    /// them**, not all.
    ///
    /// A list and not a single value because the interesting conditions are not
    /// all one-valued either: "the upscaler does nothing" is true at every
    /// render scale of 100 % and above, which is four of the six that row
    /// offers. Written `value = "on"` for the one-valued case and
    /// `values = [...]` otherwise; the loader accepts either and stores this.
    ///
    /// The **stored** values, not the labels: what a row is set to is
    /// [`Entry::chosen`], and on a disc-supplied list those are different
    /// strings.
    pub values: Vec<Value>,
}

impl Condition {
    /// Whether `held` is one of the values this condition names.
    #[must_use]
    pub fn matches(&self, held: Option<&Value>) -> bool {
        held.is_some_and(|held| self.values.iter().any(|value| value == held))
    }
}

/// A note shown against a row whose setting is currently doing nothing, or
/// less than it says.
///
/// Distinct from `disabled_by`, and the difference is who caused it. A disabled
/// row cannot be changed *now* because another row rules it out - the frame
/// limit under classic vsync. A warned row can be changed and will be stored
/// and simply will not have the effect its label promises, because of a value
/// somewhere else. Greying it would be a lie: the setting is live, it is the
/// combination that is pointless.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    /// When to show it: **every** one of these must hold.
    ///
    /// A list because a conflict is between settings, plural. A single
    /// condition can only say "while that row holds this", which describes a
    /// row that is *always* pointless under some other value - and that is a
    /// row that should not exist rather than one that needs a warning. What is
    /// worth warning about is a *combination*, and saying so takes at least two
    /// conditions: one naming this row's own offending value, one naming the
    /// other row's. Getting that wrong is not subtle - the first version of
    /// this warned at every render scale of 100 % and above whether or not the
    /// upscaler was even selected.
    pub all: Vec<Condition>,
    /// What to tell the player. Shown under the rows, once, for the first
    /// warned row on the page.
    pub message: String,
}

/// A note shown against a row whose new value is stored but cannot take effect
/// until the game is relaunched.
///
/// The third of the three things a row can say about itself, and the one the
/// other two cannot: `disabled_by` is "not now, because of that row", a
/// [`Warning`] is "stored, and pointless next to that row", and this is "stored,
/// and nothing on this machine will act on it before the next launch". Only the
/// RENDERER row is like that today - the device is made once, at boot, and every
/// pipeline and uploaded mesh hangs off it.
///
/// Unlike a warning this depends on nothing in the definition, because the
/// question it answers is not about another row: it is whether the row has been
/// moved off *what the game is actually doing*. Only the composition root knows
/// that, and it says so through [`Menu::in_effect`].
#[derive(Debug, Clone, PartialEq)]
pub struct Restart {
    /// What to tell the player. Shown under the rows, the same place a
    /// [`Warning`]'s message is.
    pub message: String,
    /// Every value that describes what this setting is doing *this run*.
    ///
    /// Empty until [`Menu::in_effect`] supplies it, and until then the note is
    /// silent: a row that cannot be compared against anything has nothing
    /// truthful to say, and guessing would mean warning about a change the
    /// player has not made. It is deliberately **not** seeded from
    /// [`Menu::seed`], which reads the settings file - by the second time the
    /// menus open, the file holds the value the player just chose and comparing
    /// against it would say a change had taken effect when it had not.
    ///
    /// A list, for the same reason a [`Condition`] holds one: several rows can
    /// spell the same run. A game booted on `default` is drawing with a
    /// particular adapter *and* is on the default, so naming that adapter
    /// explicitly changes the settings file and changes nothing about the
    /// picture - and a note saying to restart for it would be false.
    in_effect: Vec<Value>,
}

/// One row of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// Goes to another page.
    Submenu {
        /// Row label.
        label: String,
        /// Index into [`Definition::pages`], resolved at load.
        target: usize,
    },
    /// Fires an action and leaves the menus to deal with it.
    Run {
        /// Row label.
        label: String,
        /// What to fire.
        action: Action,
        /// The settings keys a `launch_race` row names its race's inputs by.
        /// `None` is every other row, and an ordinary RACE launch.
        inputs: Option<LaunchInputs>,
    },
    /// Cycles a setting through a fixed list of values.
    Choice {
        /// Row label.
        label: String,
        /// The settings key the composition root knows this by.
        setting: String,
        /// The values, in the order left and right move through them.
        ///
        /// Empty until [`Menu::supply`] fills it, when the entry declared a
        /// [`ValueSource`]. A row with nothing to offer draws its label and no
        /// value and does not move, which is the honest thing for a list this
        /// source turned out not to have.
        values: Vec<Choice>,
        /// Where [`Self::Choice::values`] comes from, when not the definition.
        source: Option<ValueSource>,
        /// A parameterised query this row asked for, which `source` cannot name. `None` for a
        /// fixed name and for a query whose `of` is empty.
        query: Option<QueryRef>,
        /// The value a `mod.<id>.<key>` row takes while its mod has saved nothing for it, when
        /// its list offers it (`default` in the definition file).
        default: Option<String>,
        /// Which one is current. Seeded by [`Menu::seed`], never read off disk.
        current: usize,
        /// What makes this row inert. See [`Menu::is_disabled`].
        disabled_by: Option<Condition>,
        /// What pins it to one of its own options. See [`Pin`].
        pins: Vec<Pin>,
        /// What makes this row's setting stored but ineffective, one entry
        /// per independently-triggered combination. See [`Menu::warning`].
        warnings: Vec<Warning>,
        /// What this row says when it has been moved off the value the game is
        /// running on. See [`Menu::restart_note`].
        restart: Option<Restart>,
    },
    /// Flips a boolean setting.
    Toggle {
        /// Row label.
        label: String,
        /// The settings key the composition root knows this by.
        setting: String,
        /// Whether it is on. Seeded by [`Menu::seed`].
        on: bool,
        /// What makes this row inert. See [`Menu::is_disabled`].
        disabled_by: Option<Condition>,
        /// What makes this row's setting stored but ineffective. See [`Menu::warning`].
        warnings: Vec<Warning>,
        /// What this row says when it has been moved off the value the game is
        /// running on. See [`Menu::restart_note`].
        restart: Option<Restart>,
    },
    /// Shows what an abstract button is currently bound to.
    ///
    /// **`Menu::activate` still treats confirming this as a no-op.** A rebind
    /// needs the raw key just pressed, gone by the time an event reaches this
    /// crate's abstract buttons - `Session::maybe_begin_binding` and
    /// `oag_input::bindings::Bindings` do the rest. See
    /// `docs/architecture/menus.md`.
    Binding {
        /// Row label.
        label: String,
        /// Abstract button.
        button: Button,
    },
    /// Shows the controls bound to a switch of the program and, confirmed, fires the action
    /// that reads new ones. Unlike [`Self::Binding`] what it holds is a setting.
    Shortcut {
        /// Row label.
        label: String,
        /// The settings key the composition root knows this by.
        setting: String,
        /// What is bound, as the row shows it. Seeded by [`Menu::seed`]; empty is unbound.
        bound: String,
        /// The word an unbound row shows.
        unbound: String,
        /// What a confirm fires.
        action: Action,
    },
    /// Goes back to the previous page, or leaves the menus from the root.
    Back {
        /// Row label.
        label: String,
    },
    /// A row the disc authors that this build has nothing behind: drawn greyed, skipped by the
    /// cursor, and a click on it does nothing (the pause screen's `ONL_VIEW_INV`).
    Inert {
        /// Row label.
        label: String,
    },
}

impl Entry {
    /// The row's label.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Submenu { label, .. }
            | Self::Run { label, .. }
            | Self::Choice { label, .. }
            | Self::Toggle { label, .. }
            | Self::Binding { label, .. }
            | Self::Shortcut { label, .. }
            | Self::Inert { label }
            | Self::Back { label } => label,
        }
    }

    /// The settings key this row edits, if it edits one.
    #[must_use]
    pub fn setting(&self) -> Option<&str> {
        match self {
            Self::Choice { setting, .. }
            | Self::Toggle { setting, .. }
            | Self::Shortcut { setting, .. } => Some(setting),
            _ => None,
        }
    }

    /// What the row shows on its right-hand side, if anything.
    ///
    /// The *label*. What the setting is set to is [`Self::chosen`], and on a
    /// disc-supplied list the two are different strings.
    #[must_use]
    pub fn value(&self) -> Option<Value> {
        match self {
            Self::Choice {
                values, current, ..
            } => values
                .get(*current)
                .map(|option| Value::Text(option.label.clone())),
            Self::Toggle { on, .. } => Some(Value::Flag(*on)),
            Self::Shortcut { bound, unbound, .. } => Some(Value::Text(
                if bound.is_empty() { unbound } else { bound }.clone(),
            )),
            _ => None,
        }
    }

    /// What this row's setting is currently set to, as opposed to what it
    /// shows.
    #[must_use]
    pub fn chosen(&self) -> Option<Value> {
        match self {
            Self::Choice {
                values, current, ..
            } => values
                .get(*current)
                .map(|option| Value::Text(option.value.clone())),
            Self::Toggle { on, .. } => Some(Value::Flag(*on)),
            _ => None,
        }
    }

    /// Whether left and right move this row.
    #[must_use]
    pub fn is_adjustable(&self) -> bool {
        matches!(self, Self::Choice { .. } | Self::Toggle { .. })
    }

    /// This row's declared warnings; [`Menu::warning`] says which applies.
    #[must_use]
    pub fn warnings(&self) -> &[Warning] {
        match self {
            Self::Choice { warnings, .. } | Self::Toggle { warnings, .. } => warnings,
            _ => &[],
        }
    }

    /// This row's restart note, if it declared one.
    ///
    /// Declared, not applying: whether it currently has anything to say is
    /// [`Menu::restart_note`], which needs the value in effect this run.
    #[must_use]
    pub fn restart(&self) -> Option<&Restart> {
        match self {
            Self::Choice { restart, .. } | Self::Toggle { restart, .. } => restart.as_ref(),
            _ => None,
        }
    }

    /// What makes this row inert, if it declared anything.
    #[must_use]
    pub fn disabled_by(&self) -> Option<&Condition> {
        match self {
            Self::Choice { disabled_by, .. } | Self::Toggle { disabled_by, .. } => {
                disabled_by.as_ref()
            }
            _ => None,
        }
    }

    /// Every value this row could be set to, for the loader's own checking.
    ///
    /// Empty for a row whose list comes off a disc, which is why the check that
    /// uses this treats empty as "cannot say" rather than as "holds nothing".
    fn offers(&self) -> Vec<Value> {
        match self {
            Self::Choice { values, .. } => values
                .iter()
                .map(|option| Value::Text(option.value.clone()))
                .collect(),
            Self::Toggle { .. } => vec![Value::Flag(true), Value::Flag(false)],
            _ => Vec::new(),
        }
    }
}

mod hide;
mod page;
pub use page::{Page, RowMeta};

mod expand;
pub use expand::RowItem;
mod definition;
mod items;
pub use definition::{
    Added, BadSupport, Definition, Error, For, ModMenu, PAUSE_PAGE, PHOTO_ROW, Pause,
    SCREEN_PAGE_PREFIX, Support, pause_row_id, row_key,
};

/// What the menus did on a tick, for the composition root to act on.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuEvent {
    /// An `action` row was activated.
    Fired(Action),
    /// A `launch_race` row that names its inputs by setting key was activated.
    Launch(LaunchInputs),
    /// An item of a list page was opened, by its row id (see `items.rs`).
    OpenItem(String),
    /// A setting was moved. Apply it and persist it.
    Changed {
        /// The settings key from the definition.
        setting: String,
        /// Its new value.
        value: Value,
    },
    /// Back was pressed on the root page, so the menus are done.
    ///
    /// What that means is the caller's: quitting, or handing back to whatever
    /// was on screen before. The menus have no opinion.
    Closed,
    /// BACK left a page [`Menu::walk_in`] opened, for the screen that opened it to take over.
    LeftWalkedIn,
}

/// A menu tree with a cursor in it.
#[derive(Debug, Clone)]
pub struct Menu {
    definition: Definition,
    /// The page being drawn, and everything it was reached through, oldest
    /// first. Never empty.
    stack: Vec<usize>,
    /// Selected row, **per page** rather than per stack level, parallel to
    /// [`Definition::pages`].
    ///
    /// Per page and not per visit on purpose: a player who backs out of Options
    /// lands on the row that took them there, *and* a player who goes back into
    /// it lands on the row they left. Keying it to the stack gives the first and
    /// not the second, which is the difference between a menu that is pleasant
    /// to use and one that is merely correct.
    cursor: Vec<usize>,
    /// How far the visible window has been pushed down, **per page** and
    /// parallel to [`Definition::pages`] for the reason [`Self::cursor`] is.
    ///
    /// A hint rather than the answer: [`Self::scroll`] clamps it against the
    /// page it is read for, so a window left somewhere that no longer holds the
    /// cursor - because [`Self::open`] jumped, or because a page was left near
    /// its end and re-entered - draws correctly without every caller having to
    /// remember to reset it. Only [`Self::update`] writes it, and only to say
    /// "the window really is here now", which is what stops a cursor moving
    /// back up from snapping the list to the top.
    scroll: Vec<usize>,
    /// The row a pointer last put each page's cursor on, parallel to
    /// [`Self::cursor`]. While the cursor is still there the window keeps no
    /// lookahead, so pointing at an edge row moves nothing under the pointer.
    /// A pad move clears it. See `pointer.rs`.
    pointed: Vec<Option<usize>>,
    /// How many rows fit on screen. See [`Self::set_visible_rows`].
    visible: usize,
    /// Whether only the selected row is drawn. See [`Self::solo`].
    solo: bool,
    /// Whether this title draws navigation pages as a strip. See
    /// [`Self::set_strip_layout`].
    strip_layout: bool,
    /// Whether attached rows are revealed under their parent. See `reveal.rs`.
    reveal: bool,
    /// How far each row's block has grown toward its selected width, per
    /// page and parallel to [`Self::cursor`]. See `focus.rs`.
    focus: Vec<Vec<f32>>,
    /// Ticks since the page on screen arrived, or `None` once settled. See
    /// `focus.rs`.
    arrival: Option<u32>,
    /// A finger's scroll of a long page, in rows. See `pointer.rs`.
    scroller: pointer::Scroller,
    /// The navigation sounds this menu has called for since the caller last
    /// drained them with [`Self::take_nav`].
    nav: nav::Log,
    /// What each setting is set to on a fresh install, supplied by whoever owns
    /// the settings. See [`Self::set_default`].
    defaults: Vec<(String, Value)>,
    /// The words of the footer's reset prompt. See [`Self::set_reset_label`].
    reset_label: String,
    /// See [`Self::set_item_toggle_label`].
    item_toggle_label: String,
    /// Where that prompt was drawn. See [`Self::set_reset_rect`].
    reset_rect: Option<[f32; 4]>,
    /// The title's stand-in codepoint for the reset button. See [`Self::set_reset_glyph`].
    reset_glyph: Option<char>,
    /// Rows whose Square fires a second action, by the action the row fires: `(row's action,
    /// Square's action, the prompt's words)`. See [`Self::set_square_action`].
    square_actions: Vec<(Action, Action, String)>,
    /// Whether this tree is a title's pause screen over a parked race. See
    /// [`Self::set_pause_screen`].
    pause_screen: bool,
    /// The stack depth under the page [`Menu::walk_in`] opened.
    walked_in: Option<usize>,
    /// A page was popped since the last [`Menu::take_step`].
    stepped_back: bool,
    /// The button that backs out of a page. See [`Self::set_roles`].
    roles: crate::roles::Roles,
    /// The pause screen's music list. See [`Self::set_music_list`].
    music: Option<music_list::MusicList>,
    /// See [`Menu::set_lines_below`].
    lines_below: usize,
}

/// How many rows a page shows before the caller says otherwise.
///
/// **Ours**, and picked to match what a title-supplied skin will usually
/// produce rather than to be round: seven is what the 480x272 screen fits at
/// the 28-pixel pitch measured off the original, and is what the original's own
/// main menu shows. [`visible_rows`] recomputes it from the live skin, so this
/// is only ever what a `Menu` built without one uses.
pub const DEFAULT_VISIBLE_ROWS: usize = 7;

impl Menu {
    /// Marks this tree as a pause screen over a parked race. On its root page START closes the
    /// menus (the disc's `forward="start"` redirect resumes the race) instead of confirming a
    /// row, and Back does nothing (`backward="none"`, a silent press, measured). ESCAPE, which
    /// is not a button of the original, still backs out of it through [`Self::back`].
    pub fn set_pause_screen(&mut self, pause: bool) {
        self.pause_screen = pause;
    }

    /// The buttons this menu backs out on, from `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: crate::roles::Roles) {
        self.roles = roles;
    }

    /// Opens a definition at its root page.
    #[must_use]
    pub fn new(definition: Definition) -> Self {
        let root = definition.root;
        let cursor = vec![0; definition.pages.len()];
        let scroll = vec![0; definition.pages.len()];
        let pointed = vec![None; definition.pages.len()];
        let focus = definition
            .pages
            .iter()
            .map(|page| focus::snapped(page.entries.len(), 0))
            .collect();
        let mut menu = Self {
            definition,
            stack: vec![root],
            cursor,
            scroll,
            pointed,
            visible: DEFAULT_VISIBLE_ROWS,
            solo: false,
            lines_below: 0,
            // A column until a title says otherwise, which is what both PSP
            // discs measurably say.
            strip_layout: false,
            reveal: false,
            focus,
            arrival: Some(0),
            scroller: pointer::Scroller::default(),
            nav: nav::Log::default(),
            defaults: Vec::new(),
            reset_label: String::new(),
            item_toggle_label: String::new(),
            reset_rect: None,
            reset_glyph: None,
            square_actions: Vec::new(),
            pause_screen: false,
            walked_in: None,
            stepped_back: false,
            roles: crate::roles::Roles::default(),
            music: None,
        };
        // A row that is on a page only while the host offers it starts off the page.
        menu.offer(Action::PhotoMode, false);
        menu.offer(Action::OpenModSettings, false);
        // The root opens on the row it names, as a page entered from another does: the pause
        // screen on its way back to the race.
        let root_page = &menu.definition.pages[root];
        if let Some(row) = root_page
            .opens_on
            .as_deref()
            .and_then(|id| root_page.row_with_id(id))
        {
            menu.cursor[root] = row;
            menu.focus[root] = focus::snapped(root_page.entries.len(), row);
        }
        menu
    }

    /// Seeds every row that edits `setting` with its current value.
    ///
    /// Called once by whoever owns the setting, before the menus are shown. A
    /// value that is not one of the row's declared choices is **ignored rather
    /// than added**: the definition decides what is offerable, so a stale
    /// config file moves the row to a value the player can reach instead of
    /// smuggling an unreachable one onto the list.
    ///
    /// Returns whether anything was seeded, which is how a caller notices a
    /// settings key nothing in the menus edits.
    pub fn seed(&mut self, setting: &str, value: &Value) -> bool {
        let mut seeded = false;
        for page in &mut self.definition.pages {
            for entry in &mut page.entries {
                match (entry, value) {
                    (
                        Entry::Choice {
                            setting: key,
                            values,
                            current,
                            ..
                        },
                        Value::Text(text),
                    ) if key == setting => {
                        if let Some(at) = values.iter().position(|v| &v.value == text) {
                            *current = at;
                            seeded = true;
                        }
                    }
                    (
                        Entry::Toggle {
                            setting: key, on, ..
                        },
                        Value::Flag(flag),
                    ) if key == setting => {
                        *on = *flag;
                        seeded = true;
                    }
                    (
                        Entry::Shortcut {
                            setting: key,
                            bound,
                            ..
                        },
                        Value::Text(text),
                    ) if key == setting => {
                        bound.clone_from(text);
                        seeded = true;
                    }
                    _ => {}
                }
            }
        }
        seeded
    }

    /// Tells every `restart_required` row that edits `setting` what the game is
    /// **actually doing this run**.
    ///
    /// The third narrow call alongside [`Self::seed`] and [`Self::supply`], and
    /// the distinction between it and `seed` is the whole point: `seed` says
    /// what the settings file holds, this says what the running build is doing,
    /// and a restart note exists precisely for the setting where those two can
    /// disagree. Seeding both from the file would make the note vanish the
    /// second time the menus opened - by then the file holds the value the
    /// player chose, and nothing would be left to compare it against.
    ///
    /// Called after [`Self::supply`], for the same reason `seed` is: on a
    /// disc-supplied or machine-supplied list there is nothing to compare
    /// against until the list is there.
    ///
    /// Returns whether any row took it, which is how a caller notices a key
    /// nothing defers - a `restart_required` row nobody supplies is silent, and
    /// silence is what this is meant to prevent.
    pub fn in_effect(&mut self, setting: &str, values: &[Value]) -> bool {
        let mut told = false;
        for page in &mut self.definition.pages {
            for entry in &mut page.entries {
                let (key, restart) = match entry {
                    Entry::Choice {
                        setting, restart, ..
                    }
                    | Entry::Toggle {
                        setting, restart, ..
                    } => (setting, restart),
                    _ => continue,
                };
                if key == setting
                    && let Some(restart) = restart.as_mut()
                {
                    values.clone_into(&mut restart.in_effect);
                    told = true;
                }
            }
        }
        told
    }

    /// Fills in every row whose values come from `source`.
    ///
    /// The mirror of [`Self::seed`]: that one says what a row is *set* to, this
    /// one says what it may be set to at all. Called before seeding, because a
    /// value cannot be seeded onto a list that is not there yet.
    ///
    /// Returns how many rows were filled. Supplying an empty list is allowed and
    /// is not the same as not calling this: it means the source really has
    /// nothing, and the row draws as an unusable one rather than as a lie.
    ///
    /// **The row keeps the value it was already on**, if the new list still has
    /// it, and falls to the first option otherwise. That is what makes the order
    /// of `supply` and `seed` stop mattering: resetting to index 0 instead would
    /// leave a seeded row silently showing whatever happened to be first, and
    /// the first nudge of it would persist that as the player's choice.
    pub fn supply(&mut self, source: ValueSource, values: &[Choice]) -> usize {
        let values = &value_words::supplied(&self.definition.words, source, values);
        let mut filled = 0;
        self.unhide(source);
        for page in &mut self.definition.pages {
            for entry in &mut page.entries {
                if let Entry::Choice {
                    values: list,
                    source: from,
                    current,
                    ..
                } = entry
                    && *from == Some(source)
                {
                    let held = list.get(*current).map(|option| option.value.clone());
                    values.clone_into(list);
                    *current = held
                        .and_then(|value| list.iter().position(|option| option.value == value))
                        .unwrap_or(0);
                    filled += 1;
                }
            }
        }
        if source.hidden_unless_chooseable() && values.len() < 2 {
            self.hide(source);
        }
        filled
    }

    /// Fills in every row whose `values_from` is the table form `query`, with the argument
    /// `query.of` names. Keeps the value a row was on if the new list still has it, as
    /// [`Self::supply`] does. Returns how many rows were filled.
    pub fn supply_query(&mut self, query: &QueryRef, values: &[Choice]) -> usize {
        let mut filled = 0;
        for page in &mut self.definition.pages {
            for entry in &mut page.entries {
                if let Entry::Choice {
                    values: list,
                    query: Some(from),
                    current,
                    ..
                } = entry
                    && from == query
                {
                    let held = list.get(*current).map(|option| option.value.clone());
                    values.clone_into(list);
                    *current = held
                        .and_then(|value| list.iter().position(|option| option.value == value))
                        .unwrap_or(0);
                    filled += 1;
                }
            }
        }
        filled
    }

    /// Every distinct table-form query a row carries, in page order. The caller answers each
    /// from the value of the setting `of` names ([`Self::value_of`]).
    #[must_use]
    pub fn query_refs(&self) -> Vec<QueryRef> {
        let mut refs: Vec<QueryRef> = Vec::new();
        for page in &self.definition.pages {
            for entry in &page.entries {
                if let Entry::Choice {
                    query: Some(query), ..
                } = entry
                    && !refs.contains(query)
                {
                    refs.push(query.clone());
                }
            }
        }
        refs
    }

    /// Whether the first choice row editing `setting` stands on an option that cannot be used.
    #[must_use]
    pub fn is_unusable(&self, setting: &str) -> bool {
        (self.definition.pages.iter().flat_map(|page| &page.entries))
            .find(|entry| entry.setting() == Some(setting))
            .is_some_and(|entry| entry.unavailable().is_some())
    }

    /// The value the first choice row editing `setting` is on, or `None` when no such row
    /// exists or its list is empty.
    #[must_use]
    pub fn value_of(&self, setting: &str) -> Option<&str> {
        self.definition
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .find_map(|entry| match entry {
                Entry::Choice {
                    setting: key,
                    values,
                    current,
                    ..
                } if key == setting => values.get(*current).map(|v| v.value.as_str()),
                _ => None,
            })
    }

    /// Every choice row's setting and its declared `default`, for the rows that have one.
    #[must_use]
    pub fn choice_defaults(&self) -> Vec<(&str, &str)> {
        self.definition
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .filter_map(|entry| match entry {
                Entry::Choice {
                    setting,
                    default: Some(default),
                    ..
                } => Some((setting.as_str(), default.as_str())),
                _ => None,
            })
            .collect()
    }

    /// Every choice row's setting and the value it is on, first row per setting, leaving out
    /// a row with an empty list.
    #[must_use]
    pub fn held_choices(&self) -> Vec<(&str, &str)> {
        let mut held: Vec<(&str, &str)> = Vec::new();
        for entry in self.definition.pages.iter().flat_map(|page| &page.entries) {
            if let Entry::Choice {
                setting,
                values,
                current,
                ..
            } = entry
                && let Some(value) = values.get(*current)
                && !held.iter().any(|(key, _)| key == setting)
            {
                held.push((setting.as_str(), value.value.as_str()));
            }
        }
        held
    }

    /// [`Definition::relabel_choice`] on a menu already built: the words a row
    /// draws for one of its options change, the stored value does not.
    pub fn relabel_choice(&mut self, setting: &str, value: &str, label: &str) {
        self.definition.relabel_choice(setting, value, label);
    }

    /// [`Definition::relabel_action`] on a menu already built, for a row without a second line.
    pub fn relabel_action(&mut self, action: Action, label: &str) {
        self.definition.relabel_action(action, label, None);
    }

    /// The definition, for reporting and for drawing.
    #[must_use]
    pub fn definition(&self) -> &Definition {
        &self.definition
    }

    /// The page on screen.
    #[must_use]
    pub fn page(&self) -> &Page {
        &self.definition.pages[*self.stack.last().expect("the stack is never empty")]
    }

    /// Which row is highlighted on the page being drawn.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.cursor[self.current()]
    }

    /// First row of the page being drawn that is actually on screen.
    ///
    /// Zero on every page that fits, which is most of them; the graphics and
    /// controls pages do not, and a row a player cannot see is a row they
    /// cannot set. Derived from the stored push rather than returned raw, so
    /// this is always a window that holds the cursor - see [`window_start`] for
    /// the rule and for why the list moves on the second-last visible row.
    #[must_use]
    pub fn scroll(&self) -> usize {
        if self.solo {
            return self.selected();
        }
        let pointed = self.pointed[self.current()] == Some(self.selected());
        window_start(
            self.scroll[self.current()],
            self.selected(),
            self.page().entries.len(),
            self.visible,
            usize::from(!pointed),
        )
    }

    /// How many rows fit on screen, which the row pitch decides.
    ///
    /// Set by whoever is drawing, from the live [`Skin`], because the pitch is
    /// the title's and this type has no font: see [`visible_rows`]. Left at
    /// [`DEFAULT_VISIBLE_ROWS`] by a caller that never sets it, so a menu built
    /// in a test scrolls the same way one on screen does.
    pub fn set_visible_rows(&mut self, rows: usize) {
        self.visible = rows.max(3);
    }

    /// What [`Self::set_visible_rows`] last said.
    #[must_use]
    pub fn visible_rows(&self) -> usize {
        if self.solo { 1 } else { self.visible }
    }

    /// A copy that draws the selected row alone, where the first row stands: no other row,
    /// no note under it and no scroll arrows.
    #[must_use]
    pub fn solo(&self) -> Self {
        Self {
            solo: true,
            ..self.clone()
        }
    }

    pub(super) fn is_solo(&self) -> bool {
        self.solo
    }

    /// How many detail lines the caller draws under this page's rows: the selected row's
    /// help line then goes under them.
    pub fn set_lines_below(&mut self, lines: usize) {
        self.lines_below = lines;
    }

    pub(super) fn lines_below(&self) -> usize {
        self.lines_below
    }

    /// Whether this title's navigation pages are drawn as a horizontal strip.
    ///
    /// Set by whoever is drawing, from the live [`Skin`], for the same reason
    /// [`Self::set_visible_rows`] is: whether a strip exists at all is the
    /// *title's* answer - [`oag_title::MenuStrip`] - and this type holds no
    /// skin. Which pages it then applies to is this type's own page list, so the
    /// flag says only "this disc draws strips" and [`strip::suits`] decides the
    /// rest.
    ///
    /// It reaches [`Self::update`] and nothing else. What is drawn is decided
    /// from the skin directly in [`draw_list`], so a caller that forgets this
    /// gets a strip that reads left-to-right and steps with up and down - wrong,
    /// but not a menu drawn one way and navigated another.
    ///
    /// **`crate::capture` deliberately does not set it**, which is not an
    /// oversight to fix: `--menu-page` draws one frame and never calls
    /// [`Self::update`], so the only field that would read this is never
    /// consulted. Its picture is the strip either way, because that comes off
    /// the skin.
    pub fn set_strip_layout(&mut self, strip: bool) {
        self.strip_layout = strip;
    }

    /// Index of the page being drawn.
    fn current(&self) -> usize {
        *self.stack.last().expect("the stack is never empty")
    }

    /// How deep in the tree the cursor is. `1` on the root page.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Consumes a tick of input and says what happened.
    ///
    /// Every button is taken as an **edge**, not a level: menus are not held
    /// down. `Input::take` is what the language picker uses for the same
    /// reason, and going through it here keeps one answer to "did the player
    /// press this" rather than two.
    pub fn update(&mut self, input: &mut Input) -> Vec<MenuEvent> {
        if self.strip_layout && self.reveals() {
            return self.update_revealed(input);
        }
        let mut out = Vec::new();
        let rows = self.page().entries.len();
        self.settle_music_list();

        let page = self.current();
        let mut moved = None;
        if input.take(Button::Down) && rows > 0 {
            self.cursor[page] = self.next_row(page, true);
            moved = Some(nav::Dir::Down);
        }
        if input.take(Button::Up) && rows > 0 {
            self.cursor[page] = self.next_row(page, false);
            moved = Some(nav::Dir::Up);
        }
        // The window follows the cursor and then **stays there**. Storing it is
        // the whole difference between a list that scrolls and one that snaps:
        // without this the window is only ever the tightest one holding the
        // cursor, so stepping back up off the last row would jump the page to
        // the top instead of revealing the row above.
        if let Some(dir) = moved {
            self.pointed[page] = None;
            self.scroll[page] = self.scroll();
            self.nav.when(rows > 1, nav::Nav::Moved(Some(dir)));
        }

        let right = input.take(Button::Right);
        let left = input.take(Button::Left);
        // On a page drawn as a strip, left and right are what *step* it: the
        // entries run that way on screen, so a cursor that only answered up and
        // down would be moving across an axis the page does not have. There is
        // nothing for them to adjust on such a page in any case - [`strip::suits`]
        // admits only navigation entries, and none of those carries a value - so
        // this is a choice between "step" and "do nothing", not between two
        // meanings.
        //
        // **Up and down keep working there, and that part is ours.** The
        // entries are one list however they are laid out, and a player whose
        // thumb goes down on a menu has not asked for nothing to happen. The
        // original is presumably left/right only; nothing here claims otherwise.
        if self.strip_layout && strip::suits(self.page()) && rows > 0 {
            if right {
                self.cursor[page] = (self.cursor[page] + 1) % rows;
            }
            if left {
                self.cursor[page] = (self.cursor[page] + rows - 1) % rows;
            }
            let dir = if right {
                nav::Dir::Right
            } else {
                nav::Dir::Left
            };
            self.nav
                .when((left || right) && rows > 1, nav::Nav::Moved(Some(dir)));
        } else if (right || left) && self.step_music(if right { 1 } else { -1 }) {
            // The music list takes LEFT and RIGHT whichever row the cursor is on.
        } else if (right || left)
            && let Some(event) = self.adjust(if right { 1 } else { -1 })
        {
            out.push(event);
        }

        let pause_root = self.pause_screen && self.depth() == 1;
        if pause_root && input.take(Button::Start) {
            self.nav.push(nav::Nav::Accept);
            out.push(MenuEvent::Closed);
            return out;
        }
        if input.take(Button::Cross) || input.take(Button::Start) {
            out.extend(self.activate());
        }
        if input.take(Button::Square) {
            out.extend(self.reset());
        }
        if self.roles.take_back(input) && !pause_root {
            out.extend(self.back());
        }

        out
    }

    /// What the row that edits `setting` is currently set to.
    fn held(&self, setting: &str) -> Option<Value> {
        self.definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .find(|entry| entry.setting() == Some(setting))
            .and_then(Entry::chosen)
    }

    /// Whether this row is inert because another row holds a particular value.
    ///
    /// The one piece of cross-row logic in the menus, and it is deliberately
    /// the *only* one: a definition names another row's setting and value, and
    /// the answer is read off **that row**, so this module still knows nothing
    /// about what any setting means. Vsync greys out the frame limit because
    /// the definition says so, not because `menu.rs` has heard of either.
    ///
    /// A disabled row is **greyed, not hidden**. Hiding it would change the row
    /// count under the cursor, and - worse - a player looking for a setting
    /// that has silently vanished has no way to find out what took it away.
    #[must_use]
    pub fn is_disabled(&self, entry: &Entry) -> bool {
        matches!(entry, Entry::Inert { .. })
            || self.pin(entry).is_some()
            || entry
                .disabled_by()
                .is_some_and(|condition| condition.matches(self.held(&condition.setting).as_ref()))
    }

    /// This row's warning: the first declared one that applies. See [`Entry::warnings`].
    ///
    /// A warned row is drawn normally and marked, not greyed: its setting *is*
    /// stored and *will* take effect the moment the row it conflicts with
    /// moves. Greying would say "you cannot change this", which is false.
    #[must_use]
    pub fn warning<'a>(&self, entry: &'a Entry) -> Option<&'a Warning> {
        entry.warnings().iter().find(|warning| {
            warning
                .all
                .iter()
                .all(|condition| condition.matches(self.held(&condition.setting).as_ref()))
        })
    }

    /// This row's restart note, if it has one and the row has been moved off
    /// what the game is running on.
    ///
    /// Drawn normally like a warned row and for a stronger version of the same
    /// reason: the setting is stored, it is what the next launch will use, and
    /// greying it would say "you cannot change this" about the one row a player
    /// most needs to be able to change - the way back from an adapter that will
    /// not draw.
    ///
    /// Silent until the composition root has said what is in effect, and silent
    /// while the row still holds it: a note that is on the moment the menus open
    /// is one nobody reads by the time it means something.
    #[must_use]
    pub fn restart_note<'a>(&self, entry: &'a Entry) -> Option<&'a Restart> {
        let chosen = entry.chosen();
        entry.restart().filter(|restart| {
            !restart.in_effect.is_empty()
                && !restart
                    .in_effect
                    .iter()
                    .any(|running| Some(running) == chosen.as_ref())
        })
    }

    /// The row the cursor moves to from `page`'s current one, wrapping, past any
    /// [`Entry::Inert`] row (a page of nothing but those stays put).
    fn next_row(&self, page: usize, forward: bool) -> usize {
        let entries = &self.definition.pages[page].entries;
        let rows = entries.len();
        let mut row = self.cursor[page];
        for _ in 0..rows {
            row = if forward {
                (row + 1) % rows
            } else {
                (row + rows - 1) % rows
            };
            if !matches!(entries[row], Entry::Inert { .. }) {
                return row;
            }
        }
        self.cursor[page]
    }

    /// Whether the row the cursor is on is inert.
    fn selected_is_disabled(&self) -> bool {
        self.page()
            .entries
            .get(self.selected())
            .is_some_and(|entry| self.is_disabled(entry))
    }
}

pub mod block;
mod picture;
mod reveal;
pub use picture::{Backdrop, Picture};
mod focus;
mod frame;
mod jump;
pub use jump::Spot;
pub mod nav;
mod pin;
mod unavailable;
pub mod value_words;
pub use pin::{Pin, Shows};
mod layers;
pub mod music_list;
pub mod pointer;
mod rows;
mod skin;
mod strip;

pub use frame::{Frame, read as read_frame, settings::Layout as SettingsLayout};
pub use layers::{Layers, Pose, Step, Transition};
pub(crate) use skin::selected_ink;
pub use skin::{List, Skin, Strip, visible_rows};

/// Where the visible window starts, given where it was pushed to and where the
/// cursor is.
///
/// `lookahead` is the rows kept drawn past the selected one at each end. A pad
/// or a keyboard asks for one: the row after the selected one is always drawn,
/// so a player moving down sees where they are going before they get there, and
/// the list starts moving when the cursor reaches the **second-last** visible
/// row rather than the last, the same on the way up. A pointer asks for none:
/// the window only has to hold the row it is on. That is the `floor`/`ceiling`
/// pair below.
///
/// `pushed` is a hint and this is a pure function of it, which is what lets
/// [`Menu::scroll`] be correct on a page whose stored window predates a jump:
/// anything out of range is clamped back into one rather than trusted. The two
/// ends cannot fight - `floor <= ceiling` needs only `visible >= 3` - so
/// the `max` last is safe.
///
/// `visible` is passed in rather than a constant because the row pitch is now
/// the title's, and a skin with a taller face fits fewer rows.
fn window_start(
    pushed: usize,
    selected: usize,
    rows: usize,
    visible: usize,
    lookahead: usize,
) -> usize {
    let visible = visible.max(3);
    // A page that fits never scrolls, whatever it was left holding.
    if rows <= visible {
        return 0;
    }
    let last = rows - visible;
    // Far enough down that the row under the cursor is drawn - unless the
    // cursor is on the final row, where `min(rows)` says there is nothing left
    // to keep visible and the window stops at the end of the list.
    let floor = (selected + 1 + lookahead).min(rows).saturating_sub(visible);
    // Not so far down that the row above the cursor is cut off, and not past
    // the top of the list when the cursor is on the first row.
    let ceiling = selected.saturating_sub(lookahead);
    pushed.min(last).min(ceiling).max(floor)
}

/// Rows that show something the player cannot change yet.
///
/// **Ours, and it has no counterpart on the disc.** The original has no
/// disabled rows: a Wipeout menu either offers a thing or does not list it.
/// This exists for `disabled_by`, which is a PC concern.
pub const DIMMED: [f32; 4] = [0.45, 0.5, 0.56, 1.0];
/// A setting that is stored but currently doing nothing.
///
/// Amber, and on its own channel: the other three colours already mean
/// selected, normal and inert, so a warning had to be a mark in the margin in a
/// colour none of them use rather than a fourth shade of the row itself.
pub const WARNING: [f32; 4] = [1.0, 0.76, 0.25, 1.0];

/// What one page looks like, as plain data.
///
/// The same [`Draw`](crate::frontend::Draw) vocabulary the language picker emits, so `main.rs`
/// rasterises menus with the renderer it already has and there is one text
/// path rather than two.
///
/// `skin` is where every position, size and colour comes from - see [`Skin`],
/// which is also the one place this build's own fallbacks are applied. Nothing
/// below reads a title package directly.
///
/// `bindings` answers "what is this button bound to" and is passed in rather
/// than looked up, because a keyboard is a device concern: `oag_input::keys`
/// owns the mapping, this crate owns the layout, and neither has to know how
/// the other works. `main.rs` hands over `oag_input::keys::bound_keys`.
///
/// `measure` is the width of a string in the face the entries will be drawn in,
/// on the same seam and for the same reason: the atlas is the renderer's and the
/// layout is this crate's. Only a [`strip`] reads it - a column starts every row
/// at one x - which is why it arrived with the second idiom rather than with the
/// first.
///
/// `backdrop` is the same arrangement one step further out: a frame and a
/// rectangle, already decided, rather than a movie this module would then have
/// to know how to play - or the Fury backdrop's frame, already computed, rather
/// than its clock. `None` draws the rows on whatever the frame put down, or
/// black if it put down nothing - see [`Picture`].
///
/// # Two idioms, and the disc picks
///
/// A page is drawn as a column of rows ([`rows`]) unless the title authors a
/// horizontal strip and the page has nothing to put in a value column, in which
/// case it is drawn as one ([`strip`]). Wipeout HD is the title that does; both
/// PSP titles measurably do not. See [`oag_title::MenuStrip`].
#[must_use]
pub fn draw_list(
    menu: &Menu,
    skin: &Skin,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    measure: &dyn Fn(&str) -> f32,
    backdrop: Option<Picture>,
    frame: &Frame,
    // A parked race showing through instead of this frame's own
    // clear/background/marks - see `Frame::backdrops`. Needed alongside
    // `backdrop: None`, which an ordinary no-movie title reaches too.
    race_behind: bool,
) -> Layers {
    let page = menu.page();

    // Frame::backdrops's own clear/picture/marks order - see its doc for why
    // a race behind the menus drops anything covering the whole screen.
    let mut layers = Layers::behind(skin, frame, backdrop, race_behind);
    layers.push_page_title(skin, frame, &page.id, page.title.clone());

    // Which idiom a page is drawn in is the *title's* answer first and this
    // page's second: a strip needs a disc that authors one, and a page with
    // nothing to put in a value column. Everything else is a row list, which is
    // every page on both PSP titles and all but the root on Wipeout HD.
    layers.body = match skin.strip().filter(|_| strip::suits(page)) {
        Some(strip) => strip::draw(menu, skin, strip, measure, frame),
        None => rows::draw(menu, skin, bindings, measure, frame),
    };
    if let Some(art) = &frame.music_list {
        music_list::draw(menu, skin, frame, art, &mut layers.body);
    }
    if !menu.is_solo() {
        layers.body.extend(frame.scroll_arrows_for(
            menu.scroll(),
            menu.visible_rows(),
            page.entries.len(),
        ));
    }

    layers
}

#[cfg(test)]
mod tests;
