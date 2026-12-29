//! What the game says about itself while it is driven.
//!
//! One [`State`] per frame, written as a JSON line whenever it changed (`--state-log`, or stderr).
//! It is built by the composition root from the stage on screen; nothing in it is parsed from a
//! picture.

use serde::Serialize;

/// One option of a choice row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Opt {
    /// What the setting stores.
    pub value: String,
    /// What the row shows.
    pub label: String,
    /// Why this option cannot be used yet or at all, when it cannot. The menus still offer it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
}

/// One row of the screen that has focus: a menu row, a picker entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Row {
    /// Position on the screen.
    pub index: usize,
    /// The row's stable id (`menu.toml`'s `id`, or a picker entry's id), when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// What the row says.
    pub label: String,
    /// What an `action` row fires (`launch_race`, `quit`): the same in every language, unlike the label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// `submenu`, `action`, `choice`, `toggle`, `binding`, `back` or `entry`.
    pub kind: &'static str,
    /// The settings key a `choice` or `toggle` row edits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    /// What a `choice` row is set to (the stored value, not the label), or `on`/`off`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The options a `choice` row steps through.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<Opt>,
    /// `false` for a row greyed out.
    pub enabled: bool,
}

/// The focused row, repeated outside the list so a reader need not index into it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Focus {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
}

/// The screen that takes input: a menu page, or whatever is open over it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Screen {
    /// `page` for an ordinary menu page, else what is open over it (`picker`, `campaign`, `prompt`...).
    pub kind: String,
    /// The page id, or the overlay's own (`track-select`, `ship-select`).
    pub id: String,
    /// The heading.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The focused row; `None` on a screen that reports no rows (`rows` is then empty).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Focus>,
    /// The buttons that move focus forward and back, when the screen knows them (a picker does);
    /// `None` leaves the driver to find out by pressing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<(&'static str, &'static str)>,
    /// Every row, in order.
    pub rows: Vec<Row>,
    /// A transition is running and presses are not taken yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub busy: bool,
    /// Which way the zoom of the page change in flight runs, `forward`, `back` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<&'static str>,
    /// The line under a join screen's rows (a room's settings, and on 2048 the player's ship),
    /// or why a selection screen's focused entry cannot be confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footnote: Option<String>,
    /// The campaign's `Selector` pulse clock in whole milliseconds, on the two screens that have
    /// one (`Grid Selection`, `Cell Selection`); how a drive sees a re-entry resume it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pulse_ms: Option<u32>,
    /// `open` or `closed` on a screen that has a Help overlay to open (a selection screen whose
    /// XML authors one), else `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<&'static str>,
    /// How far the craft is zoomed on a Ship Select the player can turn, as the degrees of lens
    /// taken off (`0.00` at rest).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_zoom: Option<String>,
    /// The craft's turn about X and Y in radians, `x,y`, on the same screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_turn: Option<String>,
    /// The selected entry's own description in the Help overlay (a team's `Team Ship Help`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_text: Option<String>,
    /// The entry whose preview mesh a selection screen is drawing, `none` while it draws none.
    /// It follows the focus once the entry's read has landed, which a headless drive's ticks can
    /// outrun: wait for it before a `screenshot`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// The rows on screen of a selection screen that lists its entries, `first-last` by index
    /// (inclusive); `None` on one that shows one entry at a time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// [`Self::preview`] for the second half of the shared two-person ship page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner_preview: Option<String>,
    /// How many liveries a ship screen's selected entry offers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liveries: Option<u32>,
    /// How often the drawn craft was built again for the same entry and livery: a player's skin
    /// file changed under it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repaints: Option<u32>,
}

/// The race the game resolved: what it launched, or is racing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Resolved {
    /// The disc image the track and rules come from.
    pub source: String,
    /// Where the craft come from, when that is another release (a two-title race page).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_source: Option<String>,
    /// The title the source is, once loaded (`stage=race`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The circuit's entry name; `None` is the source's own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    /// A foreign track file raced instead of any circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The teams of the people seated after the first, in seat order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seat_teams: Vec<String>,
    /// The mode, as the menus name it (`time_trial`). Absent while a campaign event
    /// loads, which names its own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mode: String,
    /// The simulation mods the race runs (`oag_raceplay::extensions`), on `stage=race`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<String>,
    /// What the first person's craft holds (`Weapon::as_type`), on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pickup: Option<String>,
    /// The kills or points an Eliminator ends on, on `stage=race` in that mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<u32>,
    /// The Eliminator rule set when it is not the title's own (`fury`), on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
}

/// Everything reported after one frame.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct State {
    /// The simulation tick the frame ended on. Not part of the change test.
    pub tick: u64,
    /// `launcher`, `loading`, `frontend`, `menu` or `race`.
    pub stage: String,
    /// What the boot sequence is showing, on `stage=frontend`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frontend: Option<String>,
    /// The event the campaign map's cursor is on (Wipeout 2048), on `stage=frontend`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_event: Option<String>,
    /// The page of the event card open over the campaign map (Wipeout 2048), on `stage=frontend`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_card: Option<String>,
    /// The menu page under whatever overlay is open, on `stage=menu`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// The screen that takes input, on `stage=menu`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<Screen>,
    /// `landed` once the reads a selection screen opens on are in, `reading` before, on
    /// `stage=menu`: a script waits for it to see a screen open with nothing to wait for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_reads: Option<String>,
    /// The resolved race, from the frame a launch begins loading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race: Option<Resolved>,
    /// Photo mode's lens (`internal`, `close`, `track`), or `none` when it is closed, on
    /// `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    /// Photo mode's picture controls as `exposure=33 saturation=20 speed_blur=0 dof=off
    /// aperture=40 focus=20`, while it is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_fx: Option<String>,
    /// A photo mode shot of several frames under way as `drawn/frames`, or `none`, while the mode
    /// is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_job: Option<String>,
    /// The glass and sea target's size as `WxH` on `stage=race`, on a circuit that draws one: a
    /// photo mode shot draws it at the original's size and the frame after puts the player's
    /// back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass_target: Option<String>,
    /// Every race held under the stage on screen, bottom first, as `finished` or `paused` and
    /// whether it holds its scene: `finished:scene`, `finished:none`, `paused:scene`. A finished
    /// race under its replay watch has none (`docs/architecture/memory.md`, "A finished race
    /// held under its replay (ADR-0099 step 5)").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_races: Vec<String>,
    /// Whether the race on screen holds its scene, on `stage=race`: `false` only for a finished
    /// race whose replay watch could not hand one back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race_scene: Option<bool>,
    /// The replay viewer while a recording is being watched on `stage=race`: `opening`,
    /// `playing`, `paused`, `ended` or `stopped` (the build stops matching the recording).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<String>,
    /// The tick the viewer stands at, the length of the recording and the last tick built, as
    /// `at/length/built` (`-` before the first keyframe).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_at: Option<String>,
    /// The grid slot the viewer's picture follows, while a recording is being watched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_follow: Option<String>,
    /// `on` or `off`: whether the watched race's HUD is drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_hud: Option<String>,
    /// The line a refused screenshot drop shows over the screen, until it times out or is
    /// dismissed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// The save notice's line, when one is up.
    pub save: Option<String>,
    /// The end-of-race screen on top, `photo` for `Race End Photo` and `other` for the rest,
    /// on `stage=race` once the race has ended with an end-of-race flow built.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endrace: Option<String>,
    /// `shown` or `hidden` once a network Tournament's standings page is in, on either of
    /// the surfaces that draw one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standings: Option<String>,
    /// The race's state hash, hex, on `stage=race`. It moves with every tick, so a line is
    /// written for each tick the race steps and none while it stands still.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// The simulation's own tick count, on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sim_tick: Option<u64>,
    /// The seed the race's generator started from, in decimal, on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race_seed: Option<String>,
    /// The difficulty rung a campaign race is judged on (`Easy`, `Medium`, `Hard`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race_difficulty: Option<String>,
    /// The AI skill scale a campaign race's opponents were set to (`AI_ResolveSkillScale`'s
    /// value), on `stage=race`.
    pub campaign_skill: Option<String>,
    /// The medal a Wipeout 2048 campaign event has met so far (`Bronze` its pass, `Gold` its
    /// elite), before the race ends too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_medal: Option<String>,
    /// How many race voices a pause holds still, while any do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race_voices_held: Option<usize>,
    /// How many voices sound on the speech bus (the countdown's `ready` and `go`, the announcers),
    /// while any do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speech_voices: Option<usize>,
    /// The Pilot Assist level the player's craft flies with (`off`, `normal`, `extreme`), on
    /// `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pilot_assist: Option<String>,
    /// The control scheme the race runs (`veteran`, `novice`) and the view it is seen from
    /// (`internal`, `close`, `far`), on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_scheme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_view: Option<String>,
    /// Whether the race draws its ghost ship, on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost_visible: Option<bool>,
    /// The foliage pairs the race scene (on screen or paused under the menus) still holds as
    /// recipes, and the draws that asked for foliage depth before one was built
    /// (`race::Scene::foliage_state`); absent without a race scene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foliage_pending: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foliage_missed: Option<u32>,
    /// The SCENERY SORT the race is drawn with, which 3D holds at `depth`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenery_sort: Option<String>,
    /// What the last drawn frame counted down with, `art` or the word; absent with no count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
    /// `busy` while the race cache's fill or a circuit's read-ahead is still reading on its
    /// worker, else `idle`.
    pub background_reads: &'static str,
    /// `busy` while the menus compile the next race's pipelines, else `idle`. Read by a wait and
    /// never printed: when a compile ends is the driver's business.
    #[serde(skip)]
    pub pipelines_ahead: &'static str,
    /// How many threads the `dev` overlay lists as loading; `0` with that overlay off. Read by a
    /// wait and never printed: it changes with every stage of a load.
    #[serde(skip)]
    pub loading_threads: usize,
    /// How many out-of-tick changes (a Pilot Assist switch, a handed-over weapon) the race's
    /// recording holds, on `stage=race`; absent when the race records nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded_events: Option<usize>,
    /// `loading` while an attract demo's race loads and `running` once it is live
    /// (`session::demo`); absent in every other race.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demo: Option<String>,
    /// The Tournament in progress as `leg/legs` (`1/3`), on any stage; absent outside one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tournament: Option<String>,
    /// The Tournament's running points, every craft's added up, beside `tournament`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tournament_points: Option<u32>,
    /// The grid the Tournament leg in the race was loaded with, front to back by slot
    /// (`1,3,2`), prefixed `all:` where it places the person's craft too; absent on the first
    /// leg and in every other race.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tournament_grid: Option<String>,
    /// The results' headline (`position(1)`, `noposition`), once the end screens are built.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endrace_headline: Option<String>,
    /// `EndRace Menu`'s rows by idstring (`ER_NEXT_RACE`), while that screen is up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endrace_options: Option<Vec<String>>,
    /// The `EndRace Menu` row under the cursor, by idstring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endrace_option: Option<String>,
    /// The page of 2048's touch end-of-race screens (`summary`, `objectives`, `results`);
    /// their two tiles are in `endrace_options` and the one under the pad in `endrace_option`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endrace_page: Option<String>,
    /// Where `EndRace Rewards`' loyalty row stands: `waiting`, the reason's
    /// string id, or `done`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loyalty_reveal: Option<String>,
    /// `loading` while the in-game benchmark's race loads, `running` while it is flown and
    /// `stats` once its stats screen is up (`session::benchmark`); absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub benchmark: Option<String>,
    /// `reading` until a loading screen holds its built race and `built` from then on; absent
    /// outside a loading screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race_load: Option<String>,
    /// The root page of the menu tree on screen, on `stage=menu`: `main`, or `pause` where the
    /// menus were built over a held race.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// `up` while the `hud` page's menu stands aside for the race HUD under it, `ready` once
    /// that HUD is read and the menu is in place; absent with no preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud_preview: Option<String>,
    /// `on` or `off`: whether the race on screen draws its HUD, on `stage=race`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud: Option<String>,
    /// The name on the ghost row the last HUD draw was given (`stage=race`); absent with no ghost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost_row: Option<String>,
    /// How many slots a person flies, on `stage=race`: `0` in a demo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub humans: Option<usize>,
    /// The team names the board calls the craft nobody flew, comma-joined, on `stage=race`.
    pub craft_names: Option<String>,
    /// The team the settings hold, the single-player pick, whether or not it has been saved.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stored_team: String,
    /// The buttons the key and button hints last drawn depict, comma separated and in the order
    /// they are drawn; absent when none is up. A drive only draws the frames it is asked for, so
    /// this is as of the last one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hints: Option<String>,
    /// `hidden` while a drag holds the pointer lock, `shown` where the stage
    /// would paint a cursor, `none` where no cursor means anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl State {
    /// The same state without the tick and the count nothing prints, for "did anything change".
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        Self {
            tick: 0,
            loading_threads: 0,
            ..self.clone()
        } == Self {
            tick: 0,
            loading_threads: 0,
            ..other.clone()
        }
    }

    /// One compact JSON line.
    #[must_use]
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    }

    /// The texts a script condition may compare for `key`. Most keys have one; `focus` is the
    /// focused row's id, setting and label, so `focus=launch` and `focus="LAUNCH RACE"` both hold.
    ///
    /// Keys: `stage`, `frontend`, `map_event`, `event_card` (the open card's page number), `page`, `screen` (the overlay kind, `page` when none),
    /// `screen.id`, `screen.zoom` (`forward`, `back` or `none` while a page change runs), `screen.help` (`open` or `closed`, where the screen has a Help), `screen.window` (the listed rows on screen), `screen.preview` and `screen.partner_preview` (the entry whose mesh each half of a selection screen draws), `screen.liveries` (how many rows the livery row has), `screen.repaints` (how often the craft was built again for the same pick), `title`, `focus` (on a licence text, `id` is the first line on screen), `opening_reads`, `demo`, `tournament` (`leg/legs`), `tournament_points`, `tournament_grid`, `endrace_options` and `endrace_option` (`EndRace Menu`'s rows and cursor, by idstring), `endrace_headline`, `endrace_page`, `loyalty_reveal`, `standings` (a network Tournament's standings page, `shown` or `hidden`), `benchmark`, `race_load`, `root` (the menu tree's root page, on `stage=menu`), `rows` (the label, id and action of every row on screen, so `rows!=photo_mode` asserts an absent row), `sim_tick` (the world's tick, on `stage=race`), `race_seed` (the seed the race started from, on `stage=race`), `race_difficulty` (the rung a campaign race is judged on), `campaign_skill` (the AI skill scale its opponents were set to), `event_medal` (the medal a Wipeout 2048 campaign event has met so far), `race_voices_held` (how many voices a pause holds still, `0` when none), `speech_voices` (how many voices sound on the speech bus), `humans`, `craft_names` (the team names the board calls the craft nobody flew), `foliage_pending` and `foliage_missed` (the race scene's, paused or not), `scenery_sort` (the sort that race draws with), `count` (the countdown the last frame drew: `art`, the word, or `none`), `ghost_row` (the name on the HUD's ghost row), `hud_preview` (`up` or `ready`, the `hud` page's live preview), `footnote` (the line under a join screen's rows), `background_reads` and `pipelines_ahead` (`busy` or `idle`), `loading_threads` (how many threads the `dev` overlay lists), `stored_team`, `hints` (the buttons the hints on screen depict), and `race.title|track|track_file|team|variant|seat_teams|mode|source|craft_source|target` (`mode` is the running race's once one is on screen, the launch options' before).
    #[must_use]
    pub fn get(&self, key: &str) -> Vec<String> {
        let screen = self.screen.as_ref();
        let one = |text: Option<String>| text.into_iter().collect::<Vec<_>>();
        match key {
            "stage" => vec![self.stage.clone()],
            "frontend" => one(self.frontend.clone()),
            "map_event" => one(self.map_event.clone()),
            "event_card" => one(self.event_card.clone()),
            "page" => one(self.page.clone()),
            "opening_reads" => one(self.opening_reads.clone()),
            "screen" => one(screen.map(|s| s.kind.clone())),
            "screen.id" => one(screen.map(|s| s.id.clone())),
            "screen.window" => one(screen.and_then(|s| s.window.clone())),
            "screen.zoom" => one(screen.and_then(|s| s.zoom).map(str::to_string)),
            "screen.help" => one(screen.and_then(|s| s.help).map(str::to_string)),
            "screen.help_text" => one(screen.and_then(|s| s.help_text.clone())),
            "screen.preview" => one(screen.and_then(|s| s.preview.clone())),
            "screen.partner_preview" => one(screen.and_then(|s| s.partner_preview.clone())),
            "screen.liveries" => one(screen.and_then(|s| s.liveries).map(|n| n.to_string())),
            "screen.repaints" => one(screen.and_then(|s| s.repaints).map(|n| n.to_string())),
            "screen.craft_zoom" => one(screen.and_then(|s| s.craft_zoom.clone())),
            "screen.craft_turn" => one(screen.and_then(|s| s.craft_turn.clone())),
            "title" => one(screen.map(|s| s.title.clone())),
            "footnote" => one(screen.and_then(|s| s.footnote.clone())),
            "photo" => one(self.photo.clone()),
            "photo_fx" => one(self.photo_fx.clone()),
            "photo_job" => one(self.photo_job.clone()),
            "glass_target" => one(self.glass_target.clone()),
            "replay" => one(self.replay.clone()),
            "replay_at" => one(self.replay_at.clone()),
            "replay_follow" => one(self.replay_follow.clone()),
            "replay_hud" => one(self.replay_hud.clone()),
            "notice" => one(self.notice.clone()),
            "save" => one(self.save.clone()),
            "endrace" => one(self.endrace.clone()),
            "standings" => one(self.standings.clone()),
            "demo" => one(self.demo.clone()),
            "tournament" => one(self.tournament.clone()),
            "tournament_points" => one(self.tournament_points.map(|points| points.to_string())),
            "tournament_grid" => one(self.tournament_grid.clone()),
            "endrace_options" => self.endrace_options.clone().unwrap_or_default(),
            "endrace_option" => one(self.endrace_option.clone()),
            "endrace_headline" => one(self.endrace_headline.clone()),
            "endrace_page" => one(self.endrace_page.clone()),
            "loyalty_reveal" => one(self.loyalty_reveal.clone()),
            "benchmark" => one(self.benchmark.clone()),
            "race_load" => one(self.race_load.clone()),
            "root" => one(self.root.clone()),
            "sim_tick" => one(self.sim_tick.map(|tick| tick.to_string())),
            "race_seed" => one(self.race_seed.clone()),
            "race_difficulty" => one(self.race_difficulty.clone()),
            "campaign_skill" => one(self.campaign_skill.clone()),
            "event_medal" => one(self.event_medal.clone()),
            "race_voices_held" => vec![self.race_voices_held.unwrap_or(0).to_string()],
            "speech_voices" => vec![self.speech_voices.unwrap_or(0).to_string()],
            "hud" => one(self.hud.clone()),
            "hud_preview" => one(self.hud_preview.clone()),
            "ghost_row" => one(self.ghost_row.clone()),
            "humans" => one(self.humans.map(|humans| humans.to_string())),
            "craft_names" => one(self.craft_names.clone()),
            "foliage_pending" => one(self.foliage_pending.map(|n| n.to_string())),
            "foliage_missed" => one(self.foliage_missed.map(|n| n.to_string())),
            "scenery_sort" => one(self.scenery_sort.clone()),
            "count" => vec![self.count.clone().unwrap_or_else(|| "none".to_string())],
            "background_reads" => vec![self.background_reads.to_string()],
            "pipelines_ahead" => vec![self.pipelines_ahead.to_string()],
            "loading_threads" => vec![self.loading_threads.to_string()],
            "stored_team" => vec![self.stored_team.clone()],
            "hints" => self
                .hints
                .iter()
                .flat_map(|names| names.split(','))
                .map(str::to_string)
                .collect(),
            "cursor" => one(self.cursor.clone()),
            "rows" => screen
                .into_iter()
                .flat_map(|s| &s.rows)
                .flat_map(|row| [Some(row.label.clone()), row.id.clone(), row.action.clone()])
                .flatten()
                .collect(),
            "focus" => screen
                .and_then(|s| s.focus.as_ref())
                .map(|f| {
                    let mut all = vec![f.label.clone()];
                    all.extend(f.id.clone());
                    all.extend(f.setting.clone());
                    all
                })
                .unwrap_or_default(),
            other => {
                let Some(race) = self.race.as_ref() else {
                    return Vec::new();
                };
                match other.strip_prefix("race.") {
                    Some("title") => one(race.title.clone()),
                    Some("track") => one(race.track.clone()),
                    Some("track_file") => one(race.track_file.clone()),
                    Some("team") => one(race.team.clone()),
                    Some("variant") => one(race.variant.clone()),
                    Some("seat_teams") => race.seat_teams.clone(),
                    Some("mode") => vec![race.mode.clone()],
                    Some("target") => race.target.iter().map(u32::to_string).collect(),
                    Some("rules") => race.rules.iter().cloned().collect(),
                    Some("source") => vec![race.source.clone()],
                    Some("craft_source") => one(race.craft_source.clone()),
                    _ => Vec::new(),
                }
            }
        }
    }

    /// Whether every condition holds.
    #[must_use]
    pub fn satisfies(&self, conds: &[super::Cond]) -> bool {
        conds.iter().all(|cond| cond.holds(&self.get(&cond.key)))
    }

    /// The keys that name nothing this build reports, for a script that misspells one.
    #[must_use]
    pub fn is_key(key: &str) -> bool {
        matches!(
            key,
            "stage"
                | "frontend"
                | "map_event"
                | "event_card"
                | "page"
                | "screen"
                | "screen.id"
                | "screen.zoom"
                | "screen.help"
                | "screen.help_text"
                | "screen.window"
                | "screen.preview"
                | "screen.partner_preview"
                | "screen.liveries"
                | "screen.repaints"
                | "screen.craft_zoom"
                | "screen.craft_turn"
                | "title"
                | "footnote"
                | "focus"
                | "photo"
                | "photo_fx"
                | "photo_job"
                | "glass_target"
                | "replay"
                | "replay_at"
                | "replay_follow"
                | "replay_hud"
                | "notice"
                | "save"
                | "endrace"
                | "standings"
                | "demo"
                | "tournament"
                | "tournament_points"
                | "tournament_grid"
                | "endrace_options"
                | "endrace_option"
                | "endrace_headline"
                | "endrace_page"
                | "loyalty_reveal"
                | "benchmark"
                | "race_load"
                | "root"
                | "rows"
                | "sim_tick"
                | "race_seed"
                | "race_difficulty"
                | "campaign_skill"
                | "event_medal"
                | "race_voices_held"
                | "speech_voices"
                | "hud"
                | "hud_preview"
                | "ghost_row"
                | "humans"
                | "craft_names"
                | "foliage_pending"
                | "foliage_missed"
                | "scenery_sort"
                | "count"
                | "background_reads"
                | "pipelines_ahead"
                | "loading_threads"
                | "stored_team"
                | "hints"
                | "cursor"
                | "opening_reads"
        ) || key.strip_prefix("race.").is_some_and(|rest| {
            matches!(
                rest,
                "title"
                    | "track"
                    | "track_file"
                    | "team"
                    | "variant"
                    | "seat_teams"
                    | "mode"
                    | "source"
                    | "craft_source"
                    | "target"
                    | "rules"
            )
        })
    }
}
