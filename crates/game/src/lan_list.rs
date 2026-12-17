//! The JOIN GAME list's rows: what each discovered host says, and whether this machine can join
//! it, worked out before connecting (`oag_net::discovery::compat`). Shared by the live screen
//! (`session::lan`) and its still (`--menu-page lan-join`), so the two cannot differ.
//!
//! A row reads the host's name and its state on the left (`ADA  JOINABLE`) and, on the right,
//! the title it runs and how many are in (`WIPEOUT PULSE (1/8)`). A host this machine cannot join stays in the list, dimmed and
//! unselectable, and its reason is the line under the title while the cursor is on it; a host it
//! can join says its circuit there. **Chosen, not measured.**

use oag_net::discovery::{Advert, Compat, Local, compat};
use oag_net::online::client::RoomMods;
use oag_net::race_mods::{Lacking, lacking};
use oag_net::wire::online::Refusal;
use oag_replay::RaceMod;
use oag_ui::language::StringTable;
use oag_ui_screens::join::Join;

/// What this machine is, as the list compares a host with it.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    /// What discovery compares.
    pub local: Local<'a>,
    /// The whole-mod hashes of its installed mods whose module this build cannot run.
    pub cannot_run: &'a [oag_replay::ContentHash],
}

/// The reason line for a host whose race runs mod code this build cannot, `None` for any other.
#[must_use]
pub fn unrunnable(here: &Here<'_>, host: &Advert, strings: &StringTable) -> Option<String> {
    let mods: Vec<String> = host
        .mods
        .iter()
        .filter(|m| here.cannot_run.contains(&m.whole))
        .map(|m| m.name.to_uppercase())
        .collect();
    (!mods.is_empty()).then(|| cannot_run_line(mods.into_iter(), strings))
}

/// What a build with no module host says of the `names` it would have to run.
#[must_use]
pub fn cannot_run_line(names: impl Iterator<Item = String>, strings: &StringTable) -> String {
    let (id, english) = crate::mods::words::NO_EXTENSIONS;
    format!(
        "{}: {}",
        strings.get_or_fallback(id, english),
        names.collect::<Vec<_>>().join(", ")
    )
}

/// The reason line for the mods a host lists that this machine cannot mount: first those it
/// has another version of, each by name, id and the host's version, then those it lacks, by
/// name and id.
#[must_use]
pub fn missing_line(lacked: &Lacking<'_>, strings: &StringTable) -> String {
    let other = (!lacked.differing.is_empty()).then(|| {
        said(
            "OAG_LAN_ROW_OTHER_VERSION_MODS",
            "YOU HAVE ANOTHER VERSION OF:",
            lacked.differing.iter().map(|m| m.label().to_uppercase()),
            strings,
        )
    });
    let absent = (!lacked.absent.is_empty()).then(|| {
        lacks(
            lacked
                .absent
                .iter()
                .map(|m| format!("{} ({})", m.name, m.id).to_uppercase()),
            strings,
        )
    });
    other
        .into_iter()
        .chain(absent)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a lobby says of a server room's mods: those it has another version of (with the
/// server's version), those it lacks, and those it leaves out because they run code.
#[must_use]
pub fn server_mods_line(said: &RoomMods, strings: &StringTable) -> String {
    [
        (
            "OAG_ONLINE_SERVER_OTHER_VERSION",
            "THE SERVER HAS ANOTHER VERSION OF:",
            &said.differing,
        ),
        (
            "OAG_ONLINE_SERVER_LACKS_MODS",
            "THE SERVER DOESN'T HAVE:",
            &said.absent,
        ),
        (
            "OAG_ONLINE_SERVER_SKIPS_CODE",
            "OFF FOR THIS GAME, SERVERS DON'T RUN MOD CODE:",
            &said.left_out,
        ),
    ]
    .into_iter()
    .filter(|(_, _, mods)| !mods.is_empty())
    .map(|(id, english, mods)| {
        let names = mods.iter().map(|m| m.label().to_uppercase());
        self::said(id, english, names, strings)
    })
    .collect::<Vec<_>>()
    .join(" ")
}

/// The line for a lobby refusal of `code`, in the player's language where it is one the game
/// can say itself (`mods` is [`server_mods_line`]), else the lobby's own `text`.
#[must_use]
pub fn refusal_line(
    code: Refusal,
    text: String,
    mods: Option<String>,
    strings: Option<&StringTable>,
) -> String {
    match (code, mods) {
        (_, Some(mods)) => mods,
        (Refusal::Version, None) => versions_line(strings),
        (Refusal::NotOffered, None) => strings
            .and_then(|strings| strings.get("OAG_ONLINE_NOT_OFFERED"))
            .map_or(text, str::to_string),
        _ => text,
    }
}

/// What a player does about a lobby of another build or protocol. The lobby's own words name
/// build hashes, which do not say which side is older.
#[must_use]
pub fn versions_line(strings: Option<&StringTable>) -> String {
    strings
        .and_then(|strings| strings.get("OAG_ONLINE_VERSIONS_DIFFER"))
        .unwrap_or("THE VERSIONS DIFFER: USE THE SAME BUILD AS THE LOBBY")
        .to_string()
}

/// The lacking mods by id alone, for a line with less room than a list screen's: the REPLAYS
/// row's, which cuts at the edge.
#[must_use]
pub fn missing_ids_line(absent: &[&RaceMod], strings: &StringTable) -> String {
    lacks(absent.iter().map(|m| m.id.to_uppercase()), strings)
}

fn lacks(names: impl Iterator<Item = String>, strings: &StringTable) -> String {
    said(
        "OAG_LAN_ROW_MISSING_MODS",
        "YOU LACK THE MOD:",
        names,
        strings,
    )
}

fn said(
    id: &str,
    english: &str,
    names: impl Iterator<Item = String>,
    strings: &StringTable,
) -> String {
    format!(
        "{} {}",
        strings.get_or_fallback(id, english),
        names.collect::<Vec<_>>().join(", ")
    )
}

/// Whether the only thing between this machine and `host` is race mods it does not have as
/// the host has them,
/// which the host may send: a free seat, the same title and build, and a mod list that hashes
/// as the host says.
#[must_use]
pub fn fetchable(local: &Local<'_>, host: &Advert) -> bool {
    compat(local, host) == Compat::OtherContent
        && host.people < host.max
        && oag_net::race_mods::overall_hash(&host.mods) == host.content
        && !lacking(&host.mods, local.installed).is_empty()
}

/// The reason line for a state that cannot be joined, `None` for [`Compat::Joinable`].
/// `lacked` are the mods the host lists that this machine cannot mount: they name a content
/// difference.
#[must_use]
pub fn reason(state: Compat, lacked: &Lacking<'_>, strings: &StringTable) -> Option<String> {
    let say = |id: &str, english: &str| strings.get_or_fallback(id, english).to_string();
    match state {
        Compat::Joinable => None,
        Compat::OtherTitle => Some(say(
            "OAG_LAN_ROW_TITLE",
            "A DIFFERENT TITLE OR PRESSING, OR YOU LACK THIS TITLE'S IMAGE",
        )),
        Compat::OtherVersion => Some(say("OAG_LAN_ROW_VERSION", "A DIFFERENT VERSION")),
        Compat::OtherContent if !lacked.is_empty() => Some(missing_line(lacked, strings)),
        Compat::OtherContent => Some(say("OAG_LAN_ROW_CONTENT", "DIFFERENT MODS OR CONTENT")),
        Compat::Full => Some(say("OAG_LAN_ROW_FULL", "FULL")),
    }
}

/// The one or two words a row says for its state, `JOINABLE` for a host that can be joined.
#[must_use]
pub fn state_word(state: Compat, strings: &StringTable) -> String {
    let say = |id: &str, english: &str| strings.get_or_fallback(id, english).to_string();
    match state {
        Compat::Joinable => say("OAG_LAN_STATE_JOINABLE", "JOINABLE"),
        Compat::OtherTitle => say("OAG_LAN_STATE_TITLE", "OTHER TITLE"),
        Compat::OtherVersion => say("OAG_LAN_STATE_VERSION", "OTHER VERSION"),
        Compat::OtherContent => say("OAG_LAN_STATE_CONTENT", "OTHER MODS"),
        Compat::Full => say("OAG_LAN_STATE_FULL", "FULL"),
    }
}

/// Fills `screen` (a list) with `hosts`: their rows, the dimmed ones noted. Returns each host's
/// state, in row order.
pub fn fill(
    screen: &mut Join,
    hosts: &[Advert],
    here: &Here<'_>,
    strings: &StringTable,
) -> Vec<Compat> {
    let local = &here.local;
    // A race this build cannot run is dimmed like any other difference in the mods.
    let cannot: Vec<Option<String>> = hosts
        .iter()
        .map(|host| unrunnable(here, host, strings))
        .collect();
    let states: Vec<Compat> = hosts
        .iter()
        .zip(&cannot)
        .map(|(host, cannot)| match cannot {
            Some(_) => Compat::OtherContent,
            None => compat(local, host),
        })
        .collect();
    screen.set_seats(
        hosts
            .iter()
            .map(|host| {
                format!(
                    "{} ({}/{})",
                    host.title.to_uppercase(),
                    host.people,
                    host.max
                )
            })
            .collect(),
    );
    // The name and the state on the left, the title and the seats on the right.
    screen.set_row_labels(
        hosts
            .iter()
            .zip(&states)
            .map(|(host, state)| {
                let name: String = host.name.to_uppercase().chars().take(6).collect();
                format!("{name}  {}", state_word(*state, strings))
            })
            .collect(),
    );
    screen.set_notes(
        hosts
            .iter()
            .zip(&states)
            .zip(&cannot)
            .map(|((host, state), cannot)| {
                // A joinable host says its circuit; the others, why they cannot be joined.
                let lacked = lacking(&host.mods, local.installed);
                cannot
                    .clone()
                    .or_else(|| reason(*state, &lacked, strings))
                    .or_else(|| Some(host.track.to_uppercase()).filter(|t| !t.is_empty()))
            })
            .collect(),
        hosts
            .iter()
            .zip(&states)
            .zip(&cannot)
            .map(|((host, state), cannot)| {
                cannot.is_some() || (*state != Compat::Joinable && !fetchable(local, host))
            })
            .collect(),
    );
    states
}
