//! What a locked circuit still needs, and the line that says it, off the discs' own `<Unlock>`
//! rows and string tables (`docs/formats/race-setup.md`, "Two unlock axes";
//! `docs/formats/pure-campaign.md`, "The race box").
//!
//! **`#[ignore]`d and never run in CI**; needs the disc images (`just test-data`).

use oag_race::Mode;
use oag_raceplay::campaign::lock_line::lock_line;
use oag_raceplay::campaign::unlock::{Gate, Raced, set_unlock_all};
use oag_raceplay::catalogue::{self, Track};
use oag_records::Store;
use oag_title::Title;
use oag_ui::language::StringTable;

struct Disc {
    gate: Gate,
    tracks: Vec<Track>,
    strings: StringTable,
    campaign: String,
}

impl Disc {
    fn open(image: &str, title: &'static Title) -> Option<Self> {
        Self::at(oag_testdata::image(image)?, title)
    }

    fn at(path: std::path::PathBuf, title: &'static Title) -> Option<Self> {
        Self::speaking(path, title, "English")
    }

    fn speaking(path: std::path::PathBuf, title: &'static Title, language: &str) -> Option<Self> {
        let source = path.to_str().expect("a path");
        let mut archives = oag_assets::Archives::open(source, title).expect("the disc");
        let mut names = vec![title.plugin_definition];
        names.extend(title.track_plugin_definition);
        let documents = catalogue::documents(&mut archives, &names);
        let mut tracks = catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds);
        let (zone, _) = catalogue::zone::tracks(
            |entry| archives.locate(entry).is_some(),
            title.race.zone,
            &documents,
        );
        for track in zone {
            if !tracks.iter().any(|seen| seen.id == track.id) {
                tracks.push(track);
            }
        }
        assert!(!tracks.is_empty(), "{source}");
        let front_end = title.front_end.expect("a front end");
        let mut report = Vec::new();
        let serial = archives.layout.serial.clone();
        let languages = oag_ui::language::load::load_languages(
            &mut archives,
            front_end.offered_languages(serial.as_deref()),
            front_end.disc_strings,
            &mut report,
        );
        let strings = oag_ui::language::load::load_strings(
            &mut archives,
            &languages,
            Some(language),
            &mut report,
        );
        Some(Self {
            gate: Gate::read(title, &mut archives),
            tracks,
            strings,
            campaign: oag_records::campaign_title(title, oag_assets::Platform::Psp),
        })
    }

    /// The line of each circuit a fresh profile has not opened at Venom.
    fn fresh(&self) -> Vec<(&str, String)> {
        let raced = Raced {
            mode: Mode::SingleRace,
            class: "venom",
        };
        self.tracks
            .iter()
            .filter_map(|track| {
                self.gate
                    .lock(track, &Store::default(), &self.campaign, raced)
                    .map(|lock| (track.id.as_str(), lock_line(&lock, &self.strings)))
            })
            .collect()
    }

    fn line_of(&self, id: &str) -> Option<String> {
        self.fresh()
            .into_iter()
            .find(|(track, _)| *track == id)
            .map(|(_, line)| line)
    }
}

#[test]
#[ignore = "needs the Pulse PSP disc images"]
fn pulse_circuits_say_the_points_their_grid_asks() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd"] {
        let Some(disc) = Disc::open(image, oag_pulse::TITLE) else {
            continue;
        };
        assert_eq!(disc.tracks.len(), 24, "{image}");
        assert_eq!(disc.fresh().len(), 21, "{image}: three are open");
        assert_eq!(disc.line_of("16_Track"), None, "{image}");
        for (id, line) in [
            ("32_Track", "EARN 12 POINTS IN GRID 1"),
            ("19_Track", "EARN 16 POINTS IN GRID 2"),
            ("23_Track", "EARN 28 POINTS IN GRID 11"),
        ] {
            assert_eq!(disc.line_of(id).as_deref(), Some(line), "{image} {id}");
        }
        set_unlock_all(true);
        assert_eq!(disc.fresh(), Vec::new(), "{image}");
        set_unlock_all(false);
    }
}

/// The four kinds of row Pure's circuits carry, by the disc's own numbers and names.
#[test]
#[ignore = "needs the Pure PSP disc images"]
fn pure_circuits_say_their_own_rows() {
    for image in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        let Some(disc) = Disc::open(image, oag_pure::TITLE) else {
            continue;
        };
        for (id, line) in [
            ("Sinucit", "WIN A MEDAL IN THE ALPHA TOURNAMENT AT VENOM"),
            ("Karbonis", "WIN 10 GOLD MEDALS"),
            ("Mandrashee", "WIN 60 GOLD MEDALS"),
            ("Zone 2", "WIN A MEDAL ON PRO TOZO"),
            ("Zone 3", "WIN SILVER ON MALLAVOL"),
            ("Zone 4", "WIN GOLD ON CORIDON 12"),
        ] {
            assert_eq!(disc.line_of(id).as_deref(), Some(line), "{image} {id}");
        }
        assert_eq!(disc.line_of("Vineta K"), None, "{image}");
        set_unlock_all(true);
        assert_eq!(disc.fresh(), Vec::new(), "{image}");
        set_unlock_all(false);
    }
}

/// The titles whose circuit lists no unlock row cuts stay that way.
#[test]
#[ignore = "needs the HD, 2048 and Omega discs"]
fn hd_2048_and_omega_lock_no_circuit() {
    let discs = [
        (oag_testdata::image("hdfury-ps3-eu-dec.iso"), oag_hd::TITLE),
        (
            oag_testdata::exact("data/extracted/vita/PCSF00007"),
            oag_2048::TITLE,
        ),
        (oag_testdata::image("omega-ps4-eu.pkg"), oag_omega::TITLE),
    ];
    for (path, title) in discs {
        let Some(disc) = path.and_then(|path| Disc::at(path, title)) else {
            continue;
        };
        assert_eq!(disc.fresh(), Vec::new(), "{}", title.name);
    }
}

/// Our sentences around the disc's own grid and cup names, in the languages it ships: the longest
/// line of each game, which is also the one a layout has to hold.
#[test]
#[ignore = "needs the Pulse and Pure EU disc images"]
fn the_longest_lines_read_right_in_german_and_french() {
    for (image, title, language, id, line) in [
        (
            "pulse-psp-eu.chd",
            oag_pulse::TITLE,
            "German",
            "23_Track",
            "HOLE 28 PUNKTE IN SERIE 11",
        ),
        (
            "pulse-psp-eu.chd",
            oag_pulse::TITLE,
            "French",
            "23_Track",
            "28 POINTS DANS LA GRILLE 11",
        ),
        (
            "pure-psp-eu.chd",
            oag_pure::TITLE,
            "German",
            "Sinucit",
            "HOLE EINE MEDAILLE IM ALPHA-TURNIER IN VENOM",
        ),
        (
            "pure-psp-eu.chd",
            oag_pure::TITLE,
            "French",
            "Sinucit",
            "UNE MÉDAILLE AU TOURNOI ALPHA EN VENOM",
        ),
    ] {
        let Some(disc) =
            oag_testdata::image(image).and_then(|path| Disc::speaking(path, title, language))
        else {
            continue;
        };
        assert_eq!(
            disc.line_of(id).as_deref(),
            Some(line),
            "{image} {language}"
        );
        let longest = disc
            .fresh()
            .iter()
            .map(|(_, line)| line.chars().count())
            .max();
        assert_eq!(longest, Some(line.chars().count()), "{image} {language}");
    }
}
