//! The online lobby's room list and room, as rows on the join screen
//! ([`oag_ui_screens::join::Join`]). Shared by the live screens (`session::online`) and their
//! stills (`--menu-page online-list`, `online-room`), so the two cannot differ.
//!
//! **Ours, chosen, not measured** (Omega's own `Game List` and `GameLobby` are the model for
//! what is on them, `docs/networking/online-lobby.md`, part 1).

use oag_net::race_mods::Lacking;
use oag_net::wire::board::Board;
use oag_net::wire::online::{Member, Phase, RoomInfo, RoomSettings, Snapshot};
use oag_ui::language::StringTable;
use oag_ui_screens::join::{Join, Labels, Setting};

/// The lobby's port when an address names none: `oag-server lobby`'s own.
pub const DEFAULT_PORT: u16 = 60000;

/// The lobby ONLINE dials where the settings name none (`[online] address`, empty). Its
/// certificate is checked against this name by the certificate authorities. Its port is not
/// [`DEFAULT_PORT`], which is in the range `mosh` sessions take on a host that runs both.
pub const DEFAULT_LOBBY: &str = "lobby.oag.topaxi.com:47600";

/// The developer's two flags over the menus' connect step: `--default-lobby`, another address
/// in [`DEFAULT_LOBBY`]'s place, and `--lobby-ca`, one more certificate authority to trust.
#[derive(Debug, Clone, Default)]
pub struct LobbyFlags {
    pub default: Option<String>,
    pub ca: Option<std::path::PathBuf>,
}

impl LobbyFlags {
    /// The default lobby's address in this run.
    #[must_use]
    pub fn default_address(&self) -> String {
        self.default
            .clone()
            .unwrap_or_else(|| DEFAULT_LOBBY.to_string())
    }

    /// How a lobby with the certificate field `hash` is judged.
    ///
    /// # Errors
    ///
    /// A field that is no hash, or a `--lobby-ca` file that holds no certificate.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn trust(&self, hash: &str) -> anyhow::Result<oag_net::wt::Trust> {
        match &self.ca {
            Some(path) if hash.is_empty() => oag_net::wt::Trust::with_roots_from(path),
            _ => oag_net::wt::Trust::from_field(hash),
        }
    }
}

/// `host:port` with [`DEFAULT_PORT`] added when none is given. An IPv6 literal is
/// `[::1]:60000` with its brackets, or bare (`::1`), which is bracketed here.
#[must_use]
pub fn with_port(typed: &str) -> String {
    let typed = typed.trim();
    let has_port = |port: &str| port.parse::<u16>().is_ok();
    if let Some(rest) = typed.strip_prefix('[') {
        // `[addr]` or `[addr]:port`.
        return match rest.split_once("]:") {
            Some((_, port)) if has_port(port) => typed.to_string(),
            _ if rest.ends_with(']') => format!("{typed}:{DEFAULT_PORT}"),
            _ => format!("{typed}:{DEFAULT_PORT}"),
        };
    }
    if typed.matches(':').count() > 1 {
        // Two colons or more and no brackets: an IPv6 literal with no port.
        return format!("[{typed}]:{DEFAULT_PORT}");
    }
    if typed
        .rsplit_once(':')
        .is_some_and(|(_, port)| has_port(port))
    {
        typed.to_string()
    } else {
        format!("{typed}:{DEFAULT_PORT}")
    }
}

fn say(strings: &StringTable, id: &str, english: &str) -> String {
    strings.get_or_fallback(id, english).to_string()
}

/// Fills `screen` (a list) with the lobby's `rooms`: the owner on the left, the title and the
/// head count on the right, the circuit, class and mode as the line under the title while the
/// cursor is on it, and a room this machine cannot join dimmed with its reason. `track_name`
/// turns a circuit's entry name into the title's own name for it, else the folder is shown.
pub fn fill_list(
    screen: &mut Join,
    rooms: &[RoomInfo],
    strings: &StringTable,
    track_name: &dyn Fn(&str) -> Option<String>,
    held: Option<&Held>,
) {
    screen.set_seats(
        rooms
            .iter()
            .map(|room| {
                format!(
                    "{} ({}/{})",
                    room.settings.title.to_uppercase(),
                    room.members,
                    room.settings.max_players
                )
            })
            .collect(),
    );
    screen.set_row_labels(rooms.iter().map(|room| room_label(room, strings)).collect());
    // The mark's meaning, before anybody joins a room that carries it.
    screen.set_footnote(rooms.iter().any(|room| room.player_hosted).then(|| {
        say(
            strings,
            "OAG_ONLINE_PLAYER_HOSTED_HINT",
            "PLAYER-HOSTED: RUN BY A PLAYER, NOT THE SERVER - UNOFFICIAL",
        )
    }));
    screen.set_hint(if rooms.is_empty() {
        say(strings, "OAG_ONLINE_LIST_EMPTY", "NO GAMES YET: CREATE ONE")
    } else {
        say(
            strings,
            "OAG_ONLINE_LIST_HINT",
            "CHOOSE A GAME TO JOIN, OR MAKE ONE",
        )
    });
    // Mods the room needs and this machine lacks say their own reason first.
    let lacks = |room: &RoomInfo| {
        if !room.missing.is_empty() || !room.differing.is_empty() {
            return None;
        }
        held.and_then(|held| {
            held.lacks_room(
                &room.settings.title,
                (&room.family, &room.circuit),
                &room.settings.track,
                std::iter::once(""),
            )
        })
    };
    let notes = rooms
        .iter()
        .map(|room| {
            Some(lacks(room).map_or_else(
                || room_line(room, strings, track_name),
                |lack| lack.line(strings),
            ))
        })
        .collect();
    screen.set_notes(
        notes,
        rooms
            .iter()
            .map(|room| !room.joinable || lacks(room).is_some())
            .collect(),
    );
}

/// A room's left-hand text in the list: its owner, and beside the name the PLAYER-HOSTED mark
/// when that person's machine runs the race. The mark sits on this side because the other
/// holds the title, whose length the mark would push out of its box on the longest titles.
#[must_use]
pub fn room_label(room: &RoomInfo, strings: &StringTable) -> String {
    let owner: String = room.owner.to_uppercase().chars().take(8).collect();
    if room.player_hosted {
        let mark = say(strings, "OAG_ONLINE_PLAYER_HOSTED", "PLAYER-HOSTED");
        format!("{owner} - {mark}")
    } else {
        owner
    }
}

/// The line under the title while the cursor is on a room: its circuit, class and mode, or why the room cannot be joined (the mods it needs and this
/// machine lacks or has another version of, by name).
#[must_use]
pub fn room_line(
    room: &RoomInfo,
    strings: &StringTable,
    track_name: &dyn Fn(&str) -> Option<String>,
) -> String {
    let lacked = Lacking {
        absent: room.missing.iter().collect(),
        differing: room.differing.iter().collect(),
    };
    if !lacked.is_empty() {
        return crate::lan_list::missing_line(&lacked, strings);
    }
    if !room.joinable {
        return say(
            strings,
            "OAG_ONLINE_ROW_CLOSED",
            "NOT JOINABLE: FULL, STARTED, OR NOT YOUR TITLE, BUILD OR MODS",
        );
    }
    let track = if room.settings.track.is_empty() {
        say(strings, "OAG_ONLINE_DEFAULT_TRACK", "DEFAULT CIRCUIT")
    } else {
        track_name(&room.settings.track).unwrap_or_else(|| {
            room.settings
                .track
                .rsplit(['\\', '/'])
                .nth(1)
                .unwrap_or(&room.settings.track)
                .to_string()
        })
    };
    let mut line = format!(
        "{} / {} / {}",
        track.to_uppercase(),
        {
            let title = crate::class_names::title_named(&room.settings.title);
            let circuit = if room.settings.track.is_empty() {
                title.map_or("", |title| title.race.track)
            } else {
                &room.settings.track
            };
            crate::class_names::shown_or_own(title, circuit, &room.settings.class, strings)
        },
        oag_net::series::mode(&room.settings.mode).map_or_else(
            || room.settings.mode.replace('_', " ").to_uppercase(),
            |mode| oag_ui::menu::mode_label(mode, strings).to_uppercase()
        )
    );
    if room.settings.eliminator_kill_target > 0 {
        line.push_str(&format!(
            " / {} {}",
            say(strings, "OAG_RACE_KILLS", "KILLS"),
            room.settings.eliminator_kill_target
        ));
    }
    if oag_net::series::mode(&room.settings.mode) == Some(oag_race::Mode::ZoneBattle)
        && room.settings.zone_target > 0
    {
        line.push_str(&format!(
            " / {} {}",
            say(strings, "OAG_RACE_ZONE_TARGET", "ZONE TARGET"),
            room.settings.zone_target
        ));
    }
    // A FURY Eliminator is another race from the title's own and says so. `FURY` is a proper
    // name, not translated.
    if oag_title::eliminator::RuleSet::from_name(&room.settings.eliminator_rules)
        == Some(oag_title::eliminator::RuleSet::Fury)
    {
        line.push_str(" / FURY");
    }
    if room.settings.eliminator_score_target > 0 {
        line.push_str(&format!(
            " / {} {}",
            say(strings, "OAG_RACE_TARGET", "TARGET"),
            room.settings.eliminator_score_target
        ));
    }
    // The owner's lap count, when there is one (`0` is the mode's own).
    if room.settings.laps > 0 {
        line.push_str(&format!(
            " / {} {}",
            room.settings.laps,
            say(strings, "OAG_ONLINE_LAPS", "LAPS")
        ));
    }
    line
}

/// A member's line in the room: the name, the host mark and whether they are ready. Somebody who
/// is not after a race they were in (`raced`) is still on its end screens.
#[must_use]
pub fn member_line(member: &Member, raced: bool, strings: &StringTable) -> String {
    let mut line = member.name.to_uppercase();
    if member.owner {
        line.push_str(&format!(" ({})", say(strings, "OAG_ONLINE_HOST", "HOST")));
    }
    line.push_str(&format!(
        "  {}",
        if member.ready {
            say(strings, "OAG_ONLINE_READY", "READY")
        } else if raced {
            say(strings, "OAG_ONLINE_RESULTS", "RESULTS")
        } else {
            say(strings, "OAG_ONLINE_PICKING", "PICKING")
        }
    ));
    line
}

/// `TEAM <name>` for the ship `team` this person flies, under the room's settings on a title
/// with no Ship Select to show it. `None` for a team `teams` (the TEAM row's) does not name.
#[must_use]
pub fn own_ship_line(
    teams: &[oag_ui::menu::Choice],
    team: &str,
    strings: &StringTable,
) -> Option<String> {
    let choice = teams.iter().find(|choice| choice.value == team)?;
    Some(format!(
        "{} {}",
        say(strings, "OAG_RACE_TEAM", "TEAM"),
        choice.label.to_uppercase()
    ))
}

/// The most glyphs a seat's right-hand text holds before it runs into the `PLAYER n` label on
/// the widest face (a guest's room screen, where the rows are drawn largest).
const SEAT_GLYPHS: usize = 26;

/// A member's line in the room after a race: [`member_line`], then where they came in the room's
/// last race and in what time (`#2 1.23.45`, or the place alone for a craft that had not
/// finished). The time goes first when the line would run into the label, then the place.
/// **Chosen, not measured.**
#[must_use]
pub fn seat_line(member: &Member, board: &Board, strings: &StringTable) -> String {
    let row = board
        .rows
        .iter()
        .find(|row| row.name.eq_ignore_ascii_case(&member.name));
    let line = member_line(member, row.is_some(), strings);
    let Some(row) = row else {
        return line;
    };
    let placed = format!("{line}  #{}", row.place);
    let Some(ticks) = row.finish_ticks else {
        return placed;
    };
    let timed = format!(
        "{placed} {}",
        oag_ui_screens::endrace::draw::format_ticks(u64::from(ticks))
    );
    if timed.chars().count() <= SEAT_GLYPHS {
        timed
    } else if placed.chars().count() <= SEAT_GLYPHS {
        placed
    } else {
        line
    }
}

/// The most glyphs the line under a room's title holds on the widest face.
const HINT_GLYPHS: usize = 60;

/// The room form before the lobby has sent the room: no seat of this person's yet, so no START
/// to press. [`fill_room`] brings it back for the owner.
#[must_use]
pub fn room_form(strings: &StringTable) -> Join {
    let mut screen = Join::new(
        Labels::read_online_room(strings),
        usize::from(oag_net::wire::online::MAX_PLAYERS),
    );
    screen.hide_start(true);
    screen
}

/// The line under a room's title: the room's note, then where the room is.
#[must_use]
pub fn room_hint(room: &Snapshot, viewer: Viewer, strings: &StringTable) -> String {
    // Over the room's note and where it stands: it is why this person cannot ready.
    if let Some(lack) = viewer.lacks {
        return lack.line(strings);
    }
    let owner = viewer.owner;
    let phase = match room.phase {
        // Between a Tournament's races the note says which is next, and nobody starts it.
        Phase::Open if room.leg > 0 => return notes::line(&room.note, strings),
        Phase::Open if owner => say(
            strings,
            "OAG_ONLINE_ROOM_HINT_OWNER",
            "START THE RACE WHEN EVERYONE IS READY",
        ),
        // The owner has asked for another race: the disc's own line where its table has one
        // (HD's and Omega's `ER_HOST_RACE_AGAIN`), ours elsewhere.
        Phase::Open if room.rematch => strings.get("ER_HOST_RACE_AGAIN").map_or_else(
            || {
                say(
                    strings,
                    "OAG_ONLINE_HOST_RACE_AGAIN",
                    "THE HOST WANTS TO RACE AGAIN",
                )
            },
            str::to_uppercase,
        ),
        Phase::Open => say(strings, "OAG_ONLINE_ROOM_HINT", "THE HOST STARTS THE RACE"),
        Phase::Queued { position } => say(
            strings,
            "OAG_ONLINE_QUEUED",
            "ANOTHER GAME IS RACING: YOU ARE NUMBER %d IN LINE",
        )
        .replace("%d", &position.to_string()),
        Phase::Countdown { millis } => {
            say(strings, "OAG_ONLINE_COUNTDOWN", "THE RACE STARTS IN %d")
                .replace("%d", &millis.div_ceil(1000).to_string())
        }
        Phase::Racing if viewer.back_from_race => {
            say(strings, "OAG_ONLINE_RUNNING", "THE RACE IS RUNNING")
        }
        Phase::Racing => say(strings, "OAG_ONLINE_RACING", "THE RACE IS STARTING"),
    };
    let note = notes::line(&room.note, strings);
    let with_note = format!("{note} - {phase}");
    // **Chosen, not measured:** the line is one row of small text; past this many glyphs it
    // ran off the right edge of Pure's face. The note wins then, because it can be the only
    // place a player is told why a race did not start, where the instruction to press START
    // is also the row below it.
    if room.note.is_empty() {
        phase
    } else if with_note.chars().count() > HINT_GLYPHS {
        note
    } else {
        with_note
    }
}

/// The room's settings as its line reads them: with the circuit of the Tournament race that
/// is raced or waited for.
fn shown_settings(room: &Snapshot) -> RoomSettings {
    let mut settings = room.settings.clone();
    if let Some(track) = usize::from(room.leg)
        .checked_sub(2)
        .and_then(|after_first| settings.legs.get(after_first))
    {
        settings.track.clone_from(track);
    }
    settings
}

/// Fills `screen` (the room form) from `room`: one seat per person up to the room's size, the
/// line under the title, and - for the owner, until START is pressed - ROOM SETTINGS and MAX
/// PLAYERS. The room's circuit, class and mode stand under the rows, so a guest can see what the
/// owner chose. Only the owner has a START row, and only while the room is open. `track_name` turns a circuit's entry name into the title's own.
pub fn fill_room(
    screen: &mut Join,
    room: &Snapshot,
    viewer: Viewer,
    strings: &StringTable,
    track_name: &dyn Fn(&str) -> Option<String>,
) {
    let owner = viewer.owner;
    // Between a Tournament's races the server takes no edit.
    let between = room.leg > 0 && room.phase == Phase::Open;
    // Nobody starts a later race, not even from a room come back to while it is still raced.
    screen.hold_start(room.leg > 0 || room.phase != Phase::Open);
    screen.hide_start(!owner);
    screen.set_capacity(usize::from(room.settings.max_players));
    let open = owner && room.phase == Phase::Open;
    let editable = open && !between;
    screen.set_owner(editable.then_some(room.settings.max_players));
    screen.set_settings(if editable {
        setting_rows(&room.settings, strings)
    } else {
        Vec::new()
    });
    screen.set_seats(
        room.members
            .iter()
            .map(|m| seat_line(m, &room.board, strings))
            .collect(),
    );
    screen.set_footnote(Some(room_info(&shown_settings(room), strings, track_name)));
    // The owner's cursor on another person says what a confirm does there.
    let (id, english) = if viewer.by_touch {
        ("OAG_ONLINE_KICK_HINT_TOUCH", "TAP AGAIN TO REMOVE")
    } else {
        (
            "OAG_ONLINE_KICK_HINT",
            "CONFIRM TO REMOVE THIS PERSON FROM THE GAME",
        )
    };
    let kick = say(strings, id, english);
    screen.set_notes(
        (0..room.members.len())
            .map(|seat| (open && seat > 0).then(|| kick.clone()))
            .collect(),
        Vec::new(),
    );
    screen.set_hint(room_hint(room, viewer, strings));
}

/// The owner's settings rows for `settings`, with the values they say: laps where the mode ends
/// on them, weapons in a Single Race, barrel rolls, whether Pilot Assist is allowed, and in Zone the zone it ends at.
/// Omega's `MP Select` has each of them (`docs/networking/online-lobby.md`, part 1).
#[must_use]
pub fn setting_rows(settings: &RoomSettings, strings: &StringTable) -> Vec<(Setting, String)> {
    let mode = oag_net::series::mode(&settings.mode);
    let on_off = |on: bool| {
        if on {
            strings
                .get("FE_ON")
                .map_or_else(|| say(strings, "OAG_ONLINE_ON", "ON"), str::to_uppercase)
        } else {
            strings
                .get("FE_OFF")
                .map_or_else(|| say(strings, "OAG_ONLINE_OFF", "OFF"), str::to_uppercase)
        }
    };
    let mut rows = Vec::new();
    if mode.is_some_and(oag_net::race::mode_has_laps) {
        rows.push((
            Setting::Laps,
            match settings.laps {
                0 => say(strings, "OAG_ONLINE_LAPS_OWN", "DEFAULT"),
                n => n.to_string(),
            },
        ));
    }
    // Only a Single Race, or a Tournament of them, has the choice (`oag_net::race::room_weapons`).
    if matches!(
        mode,
        Some(oag_race::Mode::SingleRace | oag_race::Mode::Tournament)
    ) {
        rows.push((Setting::Weapons, on_off(settings.weapons)));
    }
    rows.push((Setting::BarrelRolls, on_off(!settings.no_barrel_rolls)));
    rows.push((Setting::PilotAssist, on_off(settings.pilot_assist)));
    if mode == Some(oag_race::Mode::Zone) {
        rows.push((
            Setting::ZoneTarget,
            match settings.zone_target {
                0 => say(strings, "OAG_ONLINE_ZONE_NONE", "NONE"),
                n => n.to_string(),
            },
        ));
    }
    rows
}

/// Steps one setting of `settings` by `by` (`1` is a click, `-1` the pad's left), as the room
/// screen's row does.
pub fn step_setting(settings: &mut RoomSettings, setting: Setting, by: i32) {
    match setting {
        Setting::Laps => {
            let next = step_max_players(i32::from(settings.laps), by, 0, i32::from(MAX_LAPS));
            settings.laps = u8::try_from(next).unwrap_or(settings.laps);
        }
        Setting::BarrelRolls => settings.no_barrel_rolls = !settings.no_barrel_rolls,
        Setting::PilotAssist => settings.pilot_assist = !settings.pilot_assist,
        Setting::Weapons => settings.weapons = !settings.weapons,
        Setting::ZoneTarget => settings.zone_target = step_zone_target(settings.zone_target, by),
    }
}

/// The zone target after `by` steps: none (`0`), then Omega's slider, 15 to 55 in fives, and
/// round again.
#[must_use]
pub fn step_zone_target(current: u8, by: i32) -> u8 {
    use oag_net::online::rooms::{MAX_ZONE_TARGET, MIN_ZONE_TARGET};
    let steps = i32::from((MAX_ZONE_TARGET - MIN_ZONE_TARGET) / ZONE_TARGET_STEP) + 2;
    let at = if current == 0 {
        0
    } else {
        i32::from(current.saturating_sub(MIN_ZONE_TARGET) / ZONE_TARGET_STEP) + 1
    };
    match (at + by).rem_euclid(steps) {
        0 => 0,
        n => MIN_ZONE_TARGET + u8::try_from(n - 1).unwrap_or(0) * ZONE_TARGET_STEP,
    }
}

/// The zone slider's step (Omega's `incSlide`).
const ZONE_TARGET_STEP: u8 = 5;

/// Omega's default zone target (`NitroTarget`'s `default="30"`).
pub const DEFAULT_ZONE_TARGET: u8 = 30;

/// The circuits after `first` of a Tournament of `races`: those that follow it in `tracks`,
/// the title's own list order, round again past the end. None for a single race or a `first`
/// the list does not hold. Chosen (`docs/networking/tournament.md`, "The room form").
#[must_use]
pub fn tournament_legs(tracks: &[String], first: &str, races: &str) -> Vec<String> {
    let races: usize = races.parse().unwrap_or(1);
    let Some(at) = tracks.iter().position(|track| track == first) else {
        return Vec::new();
    };
    (1..races.min(oag_net::series::MAX_LEGS))
        .map(|leg| tracks[(at + leg) % tracks.len()].clone())
        .collect()
}

/// A room's circuit, class and mode on one line.
#[must_use]
pub fn room_info(
    settings: &RoomSettings,
    strings: &StringTable,
    track_name: &dyn Fn(&str) -> Option<String>,
) -> String {
    let info = RoomInfo {
        family: String::new(),
        circuit: String::new(),
        id: 0,
        owner: String::new(),
        settings: settings.clone(),
        members: 0,
        joinable: true,
        player_hosted: false,
        missing: Vec::new(),
        differing: Vec::new(),
    };
    room_line(&info, strings, track_name)
}

/// The most laps a room asks for (`RoomSettings::laps` is `1..=20`; `0` is the mode's own).
pub const MAX_LAPS: u8 = 20;

/// The next room size or lap count: `current` moved by `by` seats, wrapping from `most` round to `fewest`
/// and back.
#[must_use]
pub fn step_max_players(current: i32, by: i32, fewest: i32, most: i32) -> i32 {
    let span = (most - fewest + 1).max(1);
    fewest + (current - fewest + by).rem_euclid(span)
}

mod held;
pub(crate) mod notes;
pub use held::{Held, Lack, flyable, pick_to_send};

/// The first of `picked` and `stored` (a ship and its livery) the family flies, else none.
pub(crate) fn family_craft(
    half: oag_title::cross_play::Half,
    picked: (String, String),
    stored: (String, String),
) -> (String, String) {
    [picked, stored]
        .into_iter()
        .find(|(ship, _)| half.flies(ship))
        .unwrap_or_default()
}

/// The ship and livery to ready with in `room`: `picked`, or, in a room open to the title's
/// family that does not fly it, the stored family ship, else the owner's, else the family's own.
pub fn room_craft(
    held: &Held,
    room: &Snapshot,
    picked: (String, String),
    stored: (String, String),
) -> (String, String) {
    let Some(half) = held.half() else {
        return picked;
    };
    if room.family != half.play().family || picked.0.is_empty() || half.flies(&picked.0) {
        return picked;
    }
    let owner = room
        .members
        .first()
        .map_or_else(String::new, |m| m.team.clone());
    let found = family_craft(half, stored, (owner, String::new()));
    if found.0.is_empty() {
        (half.race().team.to_string(), String::new())
    } else {
        found
    }
}

/// Whether `craft` stands as the pick a room is entered with: where the room has a TEAM row,
/// only if everybody there can fly it, since nobody is ready with a ship they were not shown.
pub(crate) fn pick_stands(offered: bool, flies: &[String], craft: &str) -> bool {
    !offered || oag_net::wire::can_fly(flies, craft)
}

/// The label of the team `craft` belongs to in `roster`, else `craft` itself.
pub fn craft_label(craft: &str, roster: &[oag_ui::menu::Choice]) -> String {
    let lower = craft.to_ascii_lowercase();
    roster
        .iter()
        .filter(|choice| lower.starts_with(&choice.value.to_ascii_lowercase()))
        .max_by_key(|choice| choice.value.len())
        .map_or_else(|| craft.to_string(), |choice| choice.label.clone())
}

/// Who is looking at a room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewer {
    /// This person owns it.
    pub owner: bool,
    /// What their machine lacks of it.
    pub lacks: Option<Lack>,
    /// Their menus are back from the race the room is running.
    pub back_from_race: bool,
    /// They play by touch.
    pub by_touch: bool,
}

#[cfg(test)]
mod tests;

/// The team a room pick names: `picked` when there is one, else the title's default team as the
/// RACE page's roster spells it (case aside), else the roster's first, else none.
pub fn room_team(picked: Option<&str>, default: &str, roster: &[oag_ui::menu::Choice]) -> String {
    if let Some(team) = picked {
        return team.to_string();
    }
    roster
        .iter()
        .find(|choice| choice.value.eq_ignore_ascii_case(default))
        .or_else(|| roster.first())
        .map(|choice| choice.value.clone())
        .unwrap_or_default()
}
