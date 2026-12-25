//! The JOIN GAME list's rows: what each discovered host says, and whether this machine can join
//! it, worked out before connecting (`oag_net::discovery::compat`). Shared by the live screen
//! (`session::lan`) and its still (`--menu-page lan-join`), so the two cannot differ.
//!
//! A row reads the host's name and its state on the left (`ADA  JOINABLE`) and, on the right,
//! the title it runs and how many are in (`WIPEOUT PULSE (1/8)`). A host this machine cannot join stays in the list, dimmed and
//! unselectable, and its reason is the line under the title while the cursor is on it; a host it
//! can join says its circuit and mode there, which the ship is picked by next. **Chosen, not measured.**

use oag_net::discovery::{Advert, Compat, Local, compat};
use oag_net::online::client::RoomMods;
use oag_net::race_mods::{Lacking, lacking};
use oag_net::wire::online::Refusal;
use oag_replay::RaceMod;
use oag_ui::language::StringTable;

use crate::online_screen::{Held, Lack};
use oag_ui_screens::join::{Join, Labels};

/// What this machine is, as the list compares a host with it.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    /// What discovery compares.
    pub local: Local<'a>,
    /// The whole-mod hashes of its installed mods whose module this build cannot run.
    pub cannot_run: &'a [oag_replay::ContentHash],
    /// The circuits and ships of its install.
    pub held: &'a Held,
}

/// What this machine lacks of the race `host` offers, to a joiner flying `ship`.
#[must_use]
pub fn lack_of(here: &Here<'_>, host: &Advert, ship: &str) -> Option<Lack> {
    let ships = [host.ship.as_str(), ship];
    if host.title == here.local.title {
        return here.held.lacks_race(&host.circuit, ships);
    }
    if here.held.family() != host.family {
        // Another title altogether, which `compat` says.
        return None;
    }
    here.held
        .lacks_family_race((&host.family, &host.shared_circuit), ships)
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
        (_, None) if fixed_line_id(code, &text).is_some() => fixed_line_id(code, &text)
            .zip(strings)
            .and_then(|(id, strings)| strings.get(id))
            .map_or(text, str::to_string),
        (Refusal::NotReady | Refusal::NeedPlayers, None) => strings
            .map_or(text.clone(), |strings| {
                crate::online_screen::notes::line(&text, strings)
            }),
        (Refusal::NotOffered, None) => strings
            .and_then(|strings| strings.get("OAG_ONLINE_NOT_OFFERED"))
            .map_or(text, str::to_string),
        (Refusal::LacksContent, None) => Lack::Packs.line_or_english(strings),
        (Refusal::FamilyOnly, None) => strings
            .and_then(|strings| strings.get("OAG_LAN_HD_ONLY"))
            .unwrap_or("HD SHIPS AND CIRCUITS ONLY")
            .to_string(),
        (Refusal::NoPath, None) => strings
            .and_then(|strings| strings.get("OAG_ONLINE_HOST_NO_ROUTE"))
            .unwrap_or("CAN'T CONNECT TO THIS HOST: TRY ANOTHER ROOM")
            .to_string(),
        _ => strings
            .and_then(|strings| crate::online_screen::notes::said(&text, strings))
            .map_or(text, |line| line.to_uppercase()),
    }
}

/// The id of a refusal the lobby always words one way. Another wording under the same code
/// (the hosting limits under `Full`) stays the lobby's own.
fn fixed_line_id(code: Refusal, text: &str) -> Option<&'static str> {
    Some(match (code, text) {
        (Refusal::Full, "this game is full") => "OAG_ONLINE_GAME_FULL",
        (Refusal::Started, "this game has already started") => "OAG_ONLINE_GAME_STARTED",
        (Refusal::Kicked, _) => "OAG_ONLINE_KICKED",
        (Refusal::NoSuchRoom, _) => "OAG_ONLINE_NO_SUCH_ROOM",
        (Refusal::NotOwner, _) => "OAG_ONLINE_OWNER_ONLY",
        (Refusal::Closing, _) => "OAG_ONLINE_CLOSING",
        (Refusal::NotReady, "pick a ship first") => "OAG_ONLINE_PICK_SHIP",
        (Refusal::BadName, "that name is in use") => "OAG_ONLINE_NAME_TAKEN",
        _ => return None,
    })
}

/// What a player does about a lobby of another build or protocol. The lobby's own words name
/// build hashes, which do not say which side is older.
#[must_use]
pub fn versions_line(strings: Option<&StringTable>) -> String {
    strings
        .and_then(|strings| strings.get("OAG_ONLINE_VERSIONS_DIFFER"))
        .unwrap_or("DIFFERENT VERSION: USE THE SAME ONE AS THE LOBBY")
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

/// [`reason`] as this machine says it of `host`: another title of its own family is not merely
/// another title, it wants the packs.
#[must_use]
pub fn reason_here(
    here: &Here<'_>,
    host: &Advert,
    state: Compat,
    strings: &StringTable,
) -> Option<String> {
    if state == Compat::OtherTitle && here.held.lacks_packs(&host.family) {
        return Some(Lack::Packs.line(strings));
    }
    let lacked = lacking(&host.mods, here.local.installed);
    reason(state, &lacked, strings)
}

/// The list of hosts before any has answered, `failed` being why the last join did not happen.
/// It goes on the line of its own under the rows: a row's own line replaces the hint as soon
/// as the hosts are back and one is highlighted.
pub fn browse_screen(strings: &StringTable, shown: usize, failed: Option<String>) -> Join {
    let mut screen = Join::new(Labels::read_lan_list(strings), shown).as_list();
    screen.set_footnote(failed);
    screen
}

/// The string id and English of a dial that failed: the dial's own errors name an address.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const NO_ANSWER: (&str, &str) = ("OAG_NET_NO_ANSWER", "CAN'T REACH THE RACE: TRY AGAIN");

/// Whether `error` is the dial's: its contexts name the address it dialled, or the name it
/// looked up. A host's refusal is not one.
#[cfg(not(target_arch = "wasm32"))]
fn is_dial_error(error: &anyhow::Error) -> bool {
    error.downcast_ref::<oag_net::wt::NoAnswer>().is_some()
        || error.chain().any(|cause| {
            let said = cause.to_string();
            said.starts_with("connecting to ") || said.starts_with("looking up ")
        })
}

/// What a player is told of a host that is no longer there.
pub(crate) const HOST_LEFT: (&str, &str) = ("OAG_NET_HOST_LEFT", "THE HOST LEFT THE GAME");

/// [`HOST_LEFT`] in the player's language.
#[must_use]
pub fn host_left_line(strings: &StringTable) -> String {
    strings.get_or_fallback(HOST_LEFT.0, HOST_LEFT.1).to_string()
}

/// What the player reads of an `error` that ended a join.
#[must_use]
pub fn failure_line(error: &anyhow::Error, strings: &StringTable) -> String {
    // A browser dials its own way, with no such timeout.
    #[cfg(not(target_arch = "wasm32"))]
    if is_dial_error(error) {
        let (id, english) = NO_ANSWER;
        return strings.get_or_fallback(id, english).to_string();
    }
    // The link's own words name the transport, which is no player's business.
    if oag_net::ended::host_gone(&format!("{error:#}")) {
        return host_left_line(strings);
    }
    match error.downcast_ref::<oag_net::client::LacksContent>() {
        Some(_) => Lack::Packs.line(strings),
        None => said_or_as_is(&format!("{error:#}"), strings),
    }
}

/// `why` in the player's language where it is a sentence the game or a host writes, else as
/// it is.
#[must_use]
pub fn said_or_as_is(why: &str, strings: &StringTable) -> String {
    crate::online_screen::notes::said(why, strings)
        .map_or_else(|| why.to_string(), |line| line.to_uppercase())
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
                // A row this install cannot load does not call itself joinable; the line
                // under the title says why.
                if *state == Compat::Joinable && lack_of(here, host, "").is_some() {
                    name
                } else {
                    format!("{name}  {}", state_word(*state, strings))
                }
            })
            .collect(),
    );
    screen.set_notes(
        hosts
            .iter()
            .zip(&states)
            .zip(&cannot)
            .map(|((host, state), cannot)| {
                // A joinable host says its circuit and mode; the others, why they cannot be joined.
                cannot
                    .clone()
                    .or_else(|| reason_here(here, host, *state, strings))
                    .or_else(|| lack_of(here, host, "").map(|lack| lack.line(strings)))
                    .or_else(|| Some(race_line(host, strings)).filter(|line| !line.is_empty()))
            })
            .collect(),
        hosts
            .iter()
            .zip(&states)
            .zip(&cannot)
            .map(|((host, state), cannot)| {
                cannot.is_some()
                    || lack_of(here, host, "").is_some()
                    || (*state != Compat::Joinable && !fetchable(local, host))
            })
            .collect(),
    );
    states
}

/// What a host races, as a room's line on the online list says it.
fn race_line(host: &Advert, strings: &StringTable) -> String {
    let mode = oag_net::series::mode(&host.mode).map_or_else(
        || host.mode.replace('_', " "),
        |mode| oag_ui::menu::mode_label(mode, strings),
    );
    [host.track.to_uppercase(), mode.to_uppercase()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_ui_screens::join::Labels;

    /// A host on a circuit, or flying a ship, this install lacks is a row that says so and
    /// answers nothing.
    #[test]
    fn a_host_whose_race_this_install_cannot_load_is_dimmed_and_says_why() {
        let strings = StringTable::from_xml("<Strings/>");
        let held = Held::new(
            [r"Data\Environments\16_Track\track.vex"],
            vec!["Assegai_c1".into()],
        );
        let here = Here {
            local: Local {
                family: "",
                protocol: 1,
                build: "b",
                title: "t",
                platform: "p",
                content: 7,
                installed: &[],
            },
            cannot_run: &[],
            held: &held,
        };
        for (circuit, ship, said) in [
            (r"Data\Environments\16_Track\track.vex", "Assegai", None),
            (
                r"Data\Environments\17_Track\track.vex",
                "Assegai",
                Some("YOU DON'T HAVE THIS CIRCUIT"),
            ),
            (
                "",
                "Assegai_c1",
                Some("SOMEONE PICKED A SHIP YOU DON'T HAVE"),
            ),
        ] {
            let host = Advert {
                family: String::new(),
                shared_circuit: String::new(),
                protocol: 1,
                port: 1,
                hash: [0; 32],
                name: "ada".into(),
                title: "t".into(),
                platform: "p".into(),
                build: "b".into(),
                content: 7,
                mods: Vec::new(),
                mode: "single_race".into(),
                max: 8,
                track: "VINETA K".into(),
                people: 1,
                circuit: circuit.into(),
                ship: ship.into(),
            };
            let mut screen = Join::new(Labels::read_online_list(&strings), 16).as_list();
            fill(&mut screen, std::slice::from_ref(&host), &here, &strings);
            while screen.hover() != Some(oag_ui_screens::join::Row::Seat(0)) {
                screen.step(1);
            }
            assert_eq!(
                screen.confirm().is_none(),
                said.is_some(),
                "{circuit} {ship}"
            );
            assert_eq!(
                screen.note(0),
                Some(said.unwrap_or("VINETA K / SINGLE RACE"))
            );
            assert_eq!(
                format!("{screen:?}").contains("ADA  JOINABLE"),
                said.is_none(),
                "{circuit} {ship}"
            );
        }
    }

    /// Another title's room of this title's own family, seen without the packs: the row, and the
    /// refusal of a host that found out late, both name what is missing. A title outside the
    /// family still reads that it is another title.
    #[test]
    fn a_room_that_needs_the_packs_says_so() {
        let strings = StringTable::from_xml("<Strings/>");
        let said = |slug: &str, half: Option<oag_title::cross_play::Half>| {
            let title = oag_source::title::by_slug(slug).expect("known");
            let held = Held::default().in_family(half).of_title(title);
            let here = Here {
                local: Local {
                    family: held.family(),
                    protocol: 1,
                    build: "b",
                    title: title.name,
                    platform: "p",
                    content: 7,
                    installed: &[],
                },
                cannot_run: &[],
                held: &held,
            };
            let host = Advert {
                family: "hd-fury".into(),
                shared_circuit: "vineta_k/track.vex".into(),
                protocol: 1,
                port: 1,
                hash: [0; 32],
                name: "ada".into(),
                title: "Wipeout HD".into(),
                platform: "PS3".into(),
                build: "b".into(),
                content: 7,
                mods: Vec::new(),
                mode: "single_race".into(),
                max: 8,
                track: "VINETA K".into(),
                people: 1,
                circuit: String::new(),
                ship: String::new(),
            };
            let mut screen = Join::new(Labels::read_online_list(&strings), 16).as_list();
            fill(&mut screen, &[host], &here, &strings);
            screen.note(0).map(str::to_string)
        };
        let packs = Some("HD AND FURY PACKS NEEDED".to_string());
        assert_eq!(said("wipeout-2048", None), packs);
        assert!(said("wipeout-pulse", None).is_some_and(|line| line.starts_with("A DIFFERENT")));
        let vita = oag_source::title::by_slug("wipeout-2048").expect("known");
        let both = oag_title::cross_play::Half::of(vita, ["dlc1.psarc", "dlc2.psarc"]);
        assert_ne!(said("wipeout-2048", both), packs);

        let late = anyhow::Error::from(oag_net::client::LacksContent {
            family: "hd-fury".into(),
        });
        assert_eq!(Some(failure_line(&late, &strings)), packs);
        let other = anyhow::anyhow!("refused: full");
        assert_eq!(failure_line(&other, &strings), "refused: full");
    }

    /// A lobby's refusals of a mixed room read as the LAN's lines do.
    #[test]
    fn a_mixed_room_refusal_is_said_as_the_lan_says_it() {
        for (refusal, said) in [
            (Refusal::LacksContent, "HD AND FURY PACKS NEEDED"),
            (Refusal::FamilyOnly, "HD SHIPS AND CIRCUITS ONLY"),
        ] {
            assert_eq!(refusal_line(refusal, String::new(), None, None), said);
        }
    }

    /// The lobby words these one way, so the game says them in the player's language; a
    /// wording it does not know, such as one the operator wrote, stays the lobby's.
    #[test]
    fn a_fixed_lobby_refusal_is_said_in_the_players_language() {
        let german = oag_ui::strings::project_table(Some("German"));
        let said = |code, text: &str| refusal_line(code, text.into(), None, Some(&german));
        assert_eq!(
            said(Refusal::Full, "this game is full"),
            "DIESES SPIEL IST VOLL"
        );
        assert_eq!(
            said(Refusal::NotReady, "waiting for: ADA, BO"),
            "WARTE AUF: ADA, BO"
        );
        assert_eq!(
            said(Refusal::Kicked, "the host removed you from this game"),
            "DER HOST HAT DICH AUS DEM SPIEL ENTFERNT"
        );
        assert_eq!(
            said(
                Refusal::Full,
                "the lobby is checking other hosts: try again in a moment"
            ),
            "DIE LOBBY PRÜFT ANDERE HOSTS: VERSUCHE ES GLEICH NOCH EINMAL"
        );
        assert_eq!(
            said(
                Refusal::Banned,
                "you may not use this lobby: go away (2 h left)"
            ),
            "DU DARFST DIESE LOBBY NICHT NUTZEN: GO AWAY (NOCH 2 H)"
        );
        assert_eq!(
            said(Refusal::Full, "a wording of tomorrow"),
            "a wording of tomorrow"
        );
    }

    /// A LAN host's refusal, as the join ends with it, and a server's ending while a joiner
    /// waits.
    #[test]
    fn a_lan_hosts_refusal_is_said_in_the_players_language() {
        let german = oag_ui::strings::project_table(Some("German"));
        for (sentence, said) in [
            (
                oag_net::sentences::refused(oag_net::sentences::TOURNAMENT_ONLY),
                "ABGELEHNT: DER HOST FÄHRT EIN TURNIER: NUR FÜR SEINE TEILNEHMER",
            ),
            (
                oag_net::sentences::server_ended(oag_net::sentences::HOST_STARTED),
                "DER SERVER HAT DAS RENNEN BEENDET: DER HOST HAT DAS RENNEN GESTARTET",
            ),
        ] {
            assert_eq!(failure_line(&anyhow::anyhow!(sentence), &german), said);
        }
        let own = anyhow::anyhow!("the disk is on fire");
        assert_eq!(failure_line(&own, &german), "the disk is on fire");
    }

    /// The mode on a LAN row is the language's word for it, as on the online list.
    #[test]
    fn a_hosts_mode_is_named_in_the_players_language() {
        // The title's own word for the mode, as its German language file has it.
        let german = StringTable::from_xml(&format!(
            r#"<StringTable><Entry ID="{}" String="Zeitfahren"></Entry></StringTable>"#,
            oag_race::Mode::TimeTrial.string_id()
        ));
        let host = Advert {
            family: String::new(),
            shared_circuit: String::new(),
            protocol: 1,
            port: 1,
            hash: [0; 32],
            name: "ada".into(),
            title: "t".into(),
            platform: "p".into(),
            build: "b".into(),
            content: 7,
            mods: Vec::new(),
            mode: oag_race::Mode::TimeTrial.name().into(),
            max: 8,
            track: "Vineta K".into(),
            people: 1,
            circuit: String::new(),
            ship: String::new(),
        };
        assert_eq!(race_line(&host, &german), "VINETA K / ZEITFAHREN");
    }

    /// The joiner's words for a room whose host left it: the link's own, over a real one.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_room_whose_host_left_says_so_and_not_what_the_link_said() {
        use oag_net::client::Client;
        use oag_net::lan::{Config, Hosted};
        use web_time::{Duration, Instant};

        let strings = oag_ui::strings::project_table(None);
        let params = oag_net::wire::RaceParams {
            title: "t".into(),
            people: 1,
            ..Default::default()
        };
        let (hosted, own) = Hosted::spawn(Config {
            half: None,
            mount: None,
            source: "none".into(),
            params,
            name: "ada".into(),
            track_label: "16".into(),
            port: 0,
            platform: "PSP".into(),
            build: "test".into(),
            content: 0,
            discovery_port: 0,
            legs: Vec::new(),
            share: None,
        })
        .expect("hosts");
        let to = format!("127.0.0.1:{}", hosted.port());
        let link = oag_net::wt::connect(&to, hosted.hash()).expect("connects");
        let mut bob = Client::connect(Box::new(link), "bob");
        let until = Instant::now() + Duration::from_secs(20);
        while hosted.status().names.is_empty() {
            assert!(Instant::now() < until, "bob in the room");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop((hosted, own));
        let error = loop {
            match bob.poll_welcome() {
                Ok(welcome) => assert!(welcome.is_none(), "no race"),
                Err(e) => break e,
            }
            assert!(Instant::now() < until, "the link never closed");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(
            format!("{error:#}").contains("reliable stream"),
            "{error:#}"
        );
        assert_eq!(failure_line(&error, &strings), "THE HOST LEFT THE GAME");
    }

    /// A host that died, and one gone while the mods question was up. A refusal stays one.
    #[test]
    fn every_way_a_host_is_gone_reads_the_same() {
        let strings = oag_ui::strings::project_table(None);
        for why in [
            "the connection closed: timed out".to_string(),
            oag_net::sentences::host_went_away("reliable stream: finished early"),
        ] {
            let error = anyhow::anyhow!(why.clone());
            assert_eq!(
                failure_line(&error, &strings),
                "THE HOST LEFT THE GAME",
                "{why}"
            );
        }
        let refused = anyhow::anyhow!("refused: the race is full");
        assert_ne!(failure_line(&refused, &strings), "THE HOST LEFT THE GAME");
    }

    /// Why a join failed is still on the screen once the hosts are back: a highlighted row's
    /// own line takes the hint's place.
    #[test]
    fn why_a_join_failed_outlives_the_hosts_coming_back() {
        let strings = StringTable::from_xml("<Strings/>");
        let mut screen = browse_screen(&strings, 4, Some("COULD NOT JOIN - why".into()));
        screen.set_seats(vec!["ada".into()]);
        screen.set_notes(vec![Some("VINETA K".into())], vec![false]);
        assert_eq!(screen.footnote(), Some("COULD NOT JOIN - why"));
    }
}
