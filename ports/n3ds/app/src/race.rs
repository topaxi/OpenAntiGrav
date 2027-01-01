//! A Single Race of eight round a Pulse circuit: the desktop's own `oag_raceplay` race,
//! headless, drawn from the console packs. The buttons sit where the PSP's do: B thrusts, A
//! absorbs, Y fires, X looks back, L and R are the airbrakes, the circle pad or d-pad steers
//! and pitches. SELECT changes the view, START pauses.
//!
//! The program holds no game data. It reads the converter's folder (`convert`, in
//! `packer/`) from `sdmc:/oag-n3ds/`, or from its own RomFS in a test build, and opens on a
//! menu of what that folder can race. A test folder may also hold `field.bin`, a race flown
//! on the desktop: it is flown again here first, which compares the two tick by tick and
//! times every part of the tick. With a `serial` file the GPU draws after the CPU, as citro3d
//! does it, instead of beside it. Figures go to `sdmc:/oag-n3ds/race.txt` and the speed plans
//! learned here to `sdmc:/oag-n3ds/learned/`; a finished race adds its figures to
//! `sdmc:/oag-n3ds/races.txt` ([`figures`]). The RACE page's picks are kept in
//! `sdmc:/oag-n3ds/settings.toml` ([`picks`]). Nothing else is written.

use campaign::Asked;
use ctru::prelude::*;
use finished::Finished;
use n3ds_drive::buttons;
use n3ds_drive::field;
use n3ds_drive::folders;
use n3ds_drive::locks::{Locks, NOTHING_TO_RACE, fitted, nothing_to_race};
use n3ds_drive::luck::Dealer;
use n3ds_drive::menu::{Front, cell_choice, choice};
use n3ds_drive::naming::Naming;
use n3ds_drive::pause::{Pause, ViewPick};
use n3ds_drive::replay::Pad;
use n3ds_drive::report;
use n3ds_drive::saving;
use n3ds_drive::screens::{self, Overlay};
use n3ds_drive::shell::{self, Shell};
use n3ds_drive::variants::Variants;
use n3ds_drive::warning::BootWarning;
use n3ds_drive::words::{self, ROMFS};
use n3ds_drive::{Button, Input, TICK_SECONDS};
use n3ds_sys as _;
use oag_console_pack as pack;
use oag_core::repeat::MenuNav;
use oag_raceplay::flow::{self, Command, Flow, Press, Step};
use oag_raceplay::front::options::Options;
use oag_raceplay::front::tuning::{self, Tuning};
use oag_raceplay::front::{Offer, Pick};
use oag_title::prompts::{MenuButtons, Prompt};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::quads::HudStretch;
use oag_ui::storage_warning;
use oag_ui_screens::player::Player;
use oag_ui_screens::tag_entry::Rows;

mod blasts;
#[allow(dead_code)] // the flight path is the circuit program's
mod camera;
mod campaign;
mod cards;
mod cockpit_static;
mod countdown;
mod craft;
#[allow(dead_code)] // the circuit program's halves
mod eyes;
mod figures;
mod finished;
mod flame;
#[allow(dead_code)] // reading the picture back is the time trial's sweep
mod gpu;
mod home;
mod hud;
mod launcher;
mod light;
mod link;
mod loaded;
mod loading;
mod lower;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;
#[path = "camera_math.rs"]
mod math;
mod menu_gpu;
mod meter;
mod moving;
mod music;
mod panel;
mod picks;
mod racebox;
mod records;
mod reveal;
mod saver;
mod road;
mod scene;
mod session;
mod shadow;
mod ship;
mod sound;
mod turning;
mod variant;
mod weapons;
mod world;

use loaded::Loaded;
use lower::Lower;
use session::Session;
use variant::{Plan, Variant};
use world::Over;

const REPORT: &str = "sdmc:/oag-n3ds/race.txt";
/// A `trace` test file's figures.
const TRACE: &str = "sdmc:/oag-n3ds/trace.tsv";
/// The speed plans learned on this console (`n3ds_drive::plans`).
const LEARNED: &str = "sdmc:/oag-n3ds/learned";
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;
/// Seconds a test build waits on the untouched menu before it flies itself.
const IDLE_SECONDS: f64 = 20.0;
/// The build's commit, set by `build.sh`.
const VERSION: &str = match option_env!("OAG_VERSION") {
    Some(version) => version,
    None => "unknown",
};
/// A figures pass ends after one lap of the person's craft, or here.
const PASS_TICKS: u32 = 4000;

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn short_now() -> u32 {
    now() as u32
}

fn ms(counts: f64) -> f64 {
    counts * 1e3 / f64::from(ctru_sys::SYSCLOCK_ARM11)
}

/// Mean, 95th percentile and worst of `counts`, in ms.
fn spread(counts: &mut [u32]) -> [f64; 3] {
    counts.sort_unstable();
    let total: f64 = counts.iter().map(|&c| f64::from(c)).sum();
    let at = |i: usize| counts.get(i).map_or(0.0, |&c| ms(f64::from(c)));
    [
        ms(total / counts.len().max(1) as f64),
        at(counts.len() * 95 / 100),
        at(counts.len().saturating_sub(1)),
    ]
}

/// Flies the desktop's race: whether this machine got the same, and what a tick costs.
fn check(apt: &Apt, offer: &Offer, recording: &[u8]) -> Result<Vec<String>, String> {
    let body = recording
        .strip_prefix(b"OAGFIELD")
        .ok_or("field.bin does not read")?;
    // The recording is of a Single Race (`check/src/bin/field.rs`).
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().to_owned();
    let mut session = Session::new(offer, &pick)?;
    println!("flying the desktop's race...");
    let mut parts: [Vec<u32>; 4] = Default::default();
    let mut totals = Vec::new();
    let mut differs = None;
    machine::clear_fp_flags();
    let _ = oag_physics::tick_span::take();
    for (tick, record) in body.chunks_exact(16).enumerate() {
        let word =
            |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap_or_default());
        let pad = Pad {
            held: word(0),
            x: i16::from_le_bytes([record[4], record[5]]),
            y: i16::from_le_bytes([record[6], record[7]]),
            brake: false,
        };
        let want = u64::from_le_bytes(record[8..16].try_into().unwrap_or_default());
        let before = now();
        session.tick(pad);
        let took = (now() - before) as u32;
        let split = oag_physics::tick_span::take();
        totals.push(took);
        let [_, physics, ai, collision] = split;
        let rest = took.saturating_sub(physics + ai + collision);
        for (part, value) in parts.iter_mut().zip([physics, ai, collision, rest]) {
            part.push(value);
        }
        if differs.is_none() && session.field.hash() != want {
            differs = Some(tick);
        }
        if tick % 300 == 299 {
            println!("  tick {}", tick + 1);
            if !apt.main_loop() {
                return Err("closed".to_owned());
            }
        }
    }
    let ticks = body.len() / 16;
    let mut lines = vec![match differs {
        None => format!("SAME AS DESKTOP: 8 craft, {ticks} ticks"),
        Some(tick) => format!("DIFFERS from the desktop at tick {tick}"),
    }];
    lines.push(format!(
        "load {:.0} ms, speed plans {:.0} ms",
        session.took.0, session.took.1
    ));
    lines.push("a tick, ms   mean    95%  worst".to_owned());
    let row = |name: &str, counts: &mut [u32]| {
        let [mean, p95, worst] = spread(counts);
        format!("{name:<11}{mean:6.2} {p95:6.2} {worst:6.2}")
    };
    for (name, part) in ["physics", "AI", "collision", "rest"]
        .iter()
        .zip(&mut parts)
    {
        lines.push(row(name, part));
    }
    lines.push(row("whole", &mut totals));
    lines.push(format!("FPSCR {:08x}", machine::fpscr()));
    Ok(lines)
}

fn clock(ticks: u64) -> String {
    let hundredths = ticks * 100 / 60;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// The lower screen, redrawn in place.
///
/// Only the lines that changed since `shown` are printed: a whole screen of text costs
/// enough to make a frame late.
fn hud(
    session: &Session,
    frame: &str,
    state: &str,
    weight: (usize, usize),
    shown: &mut Vec<String>,
) {
    let slot = session.field.race.core.player_slot();
    let world = &session.field.race.core.sim.world;
    let readout = session.field.readout();
    let speed = readout.speed_kmh;
    let shield = readout.shield / readout.shield_max.max(1.0) * 100.0;
    let status = if world.race[slot].finished {
        let strings = &session.field.hud.strings;
        strings.get("OAG_SPLIT_FINISHED").unwrap_or("FINISHED")
    } else {
        ""
    }
    .to_owned();
    let laps = match readout.laps {
        0 => String::new(),
        n => format!("/{n}"),
    };
    let best = readout
        .best_lap_ticks
        .map_or_else(|| "-".to_owned(), |t| clock(u64::from(t)));
    let places = session.field.race.core.places();
    let mut lines = vec![
        status,
        // A field of one has no place, as on the race's own HUD.
        if world.ship_count > 1 {
            format!("  POSITION {}/{}", places[slot], world.ship_count)
        } else {
            String::new()
        },
        format!("  SPEED    {speed:4.0} km/h"),
        format!("  LAP      {}{laps}", readout.lap.max(1)),
        format!("  TIME     {}", clock(readout.lap_ticks)),
        format!("  BEST     {best}"),
        format!("  SHIELD   {shield:3.0} %"),
        String::new(),
    ];
    // The field in order, by team.
    for place in 1..=world.ship_count {
        let craft = (0..usize::from(world.ship_count)).find(|&i| places[i] == place);
        if let Some(craft) = craft {
            let team = session.field.teams.get(craft).map_or("?", String::as_str);
            let you = if craft == slot { "  < you" } else { "" };
            lines.push(format!("  {place} {team}{you}"));
        }
    }
    lines.push(String::new());
    for part in frame.lines() {
        let part: Vec<char> = part.chars().collect();
        lines.extend(part.chunks(39).map(|row| row.iter().collect()));
    }
    lines.push(state.to_owned());
    lines.push(format!("draws {} triangles {}", weight.0, weight.1));
    lines.resize(28, String::new());
    lines.push("B go  A absorb  Y fire  X look".to_owned());
    lines.push("L/R brake  SELECT view  START pause".to_owned());
    if shown.is_empty() {
        // Whatever stood there before; a row below never writes the last column.
        print!("\x1b[2J");
    }
    shown.resize(lines.len(), "\0".to_owned());
    for (at, (line, old)) in lines.into_iter().zip(shown).enumerate() {
        if line != *old {
            print!("\x1b[{};1H{line:<39.39}", at + 1);
            *old = line;
        }
    }
}

/// The 3DS's keys as the original's buttons, each where the PSP has it.
fn held(keys: KeyPad) -> u32 {
    [
        (KeyPad::B, Button::Cross),
        (KeyPad::A, Button::Circle),
        (KeyPad::Y, Button::Square),
        (KeyPad::X, Button::Triangle),
        (KeyPad::L, Button::L),
        (KeyPad::R, Button::R),
        (KeyPad::DPAD_UP, Button::Up),
        (KeyPad::DPAD_DOWN, Button::Down),
        (KeyPad::DPAD_LEFT, Button::Left),
        (KeyPad::DPAD_RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, button)| mask | button.bit())
}

fn flush_and_wait() {
    // SAFETY: the screens are open. The console's text is in cached memory.
    unsafe {
        ctru_sys::gfxFlushBuffers();
        ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
    }
}

/// A figures pass: the desktop's autopilot flies the person's craft, from the grid.
struct Pass {
    plans: Vec<Plan>,
    at: usize,
    ticks: u32,
    meter: meter::Meter,
    results: Vec<String>,
}

/// Hands the person's craft to the autopilot and runs one tick with it: its first tick
/// learns a speed plan, seconds on this console, which belongs to no frame.
fn fly_itself(session: &mut Session) {
    session.field.leave_no_record();
    session.field.race.core.sim.set_autopilot(true);
    session.tick(Pad {
        held: 0,
        x: 0,
        y: 0,
        brake: false,
    });
}

/// A test file's `<ticks> [hold] [back] [fire] [fire-held] [fire@<tick>] [absorb@<tick>]
/// [give=<weapon>] [arm=<slot>:<weapon>]`, run as `oag-game --race` runs the same: the
/// autopilot flies the person's craft (`--autopilot`), or with `hold` thrust is held
/// (`--hold cross`); `back` also holds the rear view, `fire` presses square on the even ticks
/// (`--press square`), `fire-held` holds it, as a Cannon needs, `fire@` on that tick alone
/// (as an `--input-script` does), `absorb@` circle likewise, `give` keeps the pickup slot
/// full (`--give`), and `arm` keeps another craft's full. The
/// words that force a moment for a still are `n3ds_drive::forced`'s.
fn fly_test(session: &mut Session, asked: &str) {
    session.field.leave_no_record();
    let mut words = asked.split_whitespace();
    let ticks = words.next().and_then(|n| n.parse().ok()).unwrap_or(0_u32);
    let (mut hold, mut held, mut pressed, mut once, mut absorb) = (false, 0, 0, None, None);
    let mut forced = n3ds_drive::forced::Forced::default();
    for word in words {
        match word {
            _ if forced.take(word) => {}
            "hold" => (hold, held) = (true, held | Button::Cross.bit()),
            _ if word.starts_with("arm=") => session.field.arm(word),
            "back" => held |= Button::Triangle.bit(),
            "fire-held" => held |= Button::Square.bit(),
            "fire" => pressed |= Button::Square.bit(),
            _ if word.starts_with("fire@") => once = word[5..].parse().ok(),
            _ if word.starts_with("absorb@") => absorb = word[7..].parse().ok(),
            _ => {
                session.field.give = word.strip_prefix("give=").and_then(|name| {
                    oag_tables::weapons::Weapon::ALL
                        .into_iter()
                        .find(|weapon| weapon.as_type().eq_ignore_ascii_case(name))
                });
            }
        }
    }
    if !hold {
        session.field.race.core.sim.set_autopilot(true);
    }
    if forced.cockpit {
        session.look_from(oag_display::display::CameraView::Internal);
    }
    for tick in 0..ticks {
        forced.apply(&mut session.field, u64::from(tick));
        let mut down = if tick.is_multiple_of(2) { pressed } else { 0 };
        if once == Some(tick) {
            down |= Button::Square.bit();
        }
        if absorb == Some(tick) {
            down |= Button::Circle.bit();
        }
        session.tick(Pad {
            held: held | down,
            x: 0,
            y: 0,
            brake: false,
        });
    }
}

/// The data folder's choices, when it is one this program reads, worded in `language` where
/// the folder holds that file.
fn offer(root: &str, language: Option<&str>) -> Result<Offer, String> {
    match std::fs::read_to_string("version") {
        Ok(version) => {
            if let Some(why) = folders::refusal(root, &version) {
                return Err(why);
            }
        }
        Err(_) => {
            return Err(
                "No game data. Put the folder the\nconverter makes from your disc \
                        into\nsdmc:/oag-n3ds/"
                    .to_owned(),
            );
        }
    }
    let worded = language
        .and_then(|name| std::fs::read_to_string(n3ds_drive::disc_offer::choices_file(name)).ok());
    let text = match worded {
        Some(text) => text,
        None => std::fs::read_to_string("choices.txt").map_err(|e| format!("choices.txt: {e}"))?,
    };
    let mut offer = Offer::parse(&text)?;
    offer.language = language.map(str::to_string);
    // A folder converted before lists no Zone circuits: offer the ones it holds Zone's files of.
    if offer.circuits.zone.is_empty() {
        offer.circuits.zone = offer
            .circuits
            .race
            .iter()
            .filter(|item| {
                let at = format!("circuits/{}/{}/circuit.pack", item.id, pack::ZONE_FOLDER);
                std::path::Path::new(&at).exists()
            })
            .cloned()
            .collect();
    }
    // A folder without the file races the disc's own numbers, and the log says so.
    if let Ok(mods) = std::fs::read_to_string(tuning::FILE) {
        offer.tuning = Tuning::parse(&mods)?;
    }
    Ok(offer)
}

fn front(
    offer: &Offer,
    (locks, records): (&Locks, &oag_records::Store),
    (last_pick, race): (&Pick, Option<&Session>),
    disc: Option<&Shell>,
    options: &Options,
    (player, ask): (&Player, bool),
) -> Result<Front, String> {
    let shown = locks.offer(offer, records, &last_pick.class);
    let pick = fitted(last_pick, &shown);
    if let Some(shell) = disc
        && let Some(rows) = &shell.atlases[shell::ROWS]
    {
        let support = machine::menu_support();
        let line = rows.line_height;
        let pages = racebox::converted();
        return Front::paged(&support, &shown, &pick, &shell.strings, line, pages).map(|front| {
            front
                .in_3ds_buttons()
                .with_locks(locks.clone(), offer.clone(), records.clone())
                .with_languages(&held_languages(shell), &shell.language)
                .with_options(options.clone())
                .with_records(records.clone())
                .with_variants(variants(offer))
                .with_naming(
                    naming(
                        player,
                        shell.names.clone(),
                        buttons::menu_buttons(options, offer.title()),
                    ),
                    ask,
                )
        });
    }
    let Some(session) = race else {
        return Err("no menu without the disc's pages or a race".to_owned());
    };
    let mut strings = session.field.hud.strings.clone();
    oag_ui::strings::overlay(&mut strings, "English", &mut Vec::new());
    Front::serving(
        &machine::menu_support(),
        &shown,
        &pick,
        &strings,
        session.field.hud.default_font.line_height,
    )
    .map(|front| {
        front
            .in_3ds_buttons()
            .with_locks(locks.clone(), offer.clone(), records.clone())
            .with_options(options.clone())
            .with_records(records.clone())
            .with_variants(variants(offer))
            .with_naming(
                naming(player, None, buttons::menu_buttons(options, offer.title())),
                ask,
            )
    })
}

/// The livery row of the data folder, whose hulls and paints are the packs the converter
/// wrote.
fn variants(offer: &Offer) -> Option<Variants> {
    let hull =
        |team: &str, stem: Option<&str>| field::hull_file(oag_race::Mode::SingleRace, team, stem);
    let held = Box::new(move |team: &str, stem: &str| {
        let file = hull(team, Some(stem));
        std::path::Path::new(&format!("{file}.pack")).exists()
    });
    let painted = Box::new(move |team: &str, skin: &str| {
        let file = field::painted_file(&hull(team, None), skin);
        std::path::Path::new(&format!("{file}.pack")).exists()
    });
    Variants::read("disc", offer.title(), held, painted).ok()
}

/// The languages of `shell` the data folder words its choices in; a folder converted before
/// words one, and the row holds the language it is drawn in alone.
fn held_languages(shell: &Shell) -> Vec<oag_ui::menu::Choice> {
    shell
        .languages
        .iter()
        .filter(|language| {
            language.value == shell.language
                || std::path::Path::new(&n3ds_drive::disc_offer::choices_file(&language.value))
                    .exists()
        })
        .cloned()
        .collect()
}

/// The ship turning on whichever of the disc's pages is up.
fn turned<'a>(
    campaign: &'a mut Option<campaign::Screens>,
    racebox: &'a mut Option<racebox::RaceBox>,
) -> Option<&'a mut ship::Ship> {
    match campaign {
        Some(screens) => screens.ship(),
        None => racebox.as_mut().and_then(racebox::RaceBox::ship),
    }
}

/// The OPTIONS rows on the race about to start, and on the sound that plays it.
fn apply_options(options: &Options, session: &mut Session, audio: &mut sound::Audio) {
    session.field.apply_options(options);
    session.look_from(options.graphics.camera_view);
    audio.set_mix(&options.audio);
}

/// The lower screen's words under the menu.
fn menu_help(testing: bool) -> &'static str {
    if testing {
        "D-pad picks, A takes, START leaves.\nY, or nothing pressed for 20 s: it\n\
         flies a lap by itself for figures."
    } else {
        "D-pad picks, A takes, START leaves."
    }
}

/// The prompt for the name and tag, worded with this pad's buttons: A takes, Y deletes, B backs out.
fn naming(player: &Player, rows: Option<Rows>, buttons: MenuButtons) -> Naming {
    Naming::new(player.clone(), rows).with_button_names(buttons::button_names(buttons))
}

fn warning_page(warning: Option<&BootWarning>, shell: &Shell) -> Option<Vec<Draw>> {
    warning.map(|up| up.list(&shell.strings, shell.skin.space().size, shell.title))
}

/// The boot notice's icon while it is up, else the save notice.
fn lay_notice(
    warning: Option<&BootWarning>,
    racing: bool,
    footer: &[[f32; 4]],
    strings: &StringTable,
) {
    match warning {
        Some(up) => saver::lay_boot_icon(up.icon(), up.ticks()),
        None => saver::lay(racing, footer, strings),
    }
}

/// The menu's presses: A takes and B goes back, where in a race B thrusts. X and Y are the
/// top and left buttons, the original's Triangle and Square. `triangle_leaves` exchanges B and
/// X, for MENU BACK.
fn menu_held(keys: KeyPad, triangle_leaves: bool) -> u32 {
    let held = [
        (KeyPad::A, Button::Cross),
        (KeyPad::B, Button::Circle),
        (KeyPad::X, Button::Triangle),
        (KeyPad::Y, Button::Square),
        (KeyPad::L, Button::L),
        (KeyPad::R, Button::R),
        (KeyPad::DPAD_UP, Button::Up),
        (KeyPad::CPAD_UP, Button::Up),
        (KeyPad::DPAD_DOWN, Button::Down),
        (KeyPad::CPAD_DOWN, Button::Down),
        (KeyPad::DPAD_LEFT, Button::Left),
        (KeyPad::CPAD_LEFT, Button::Left),
        (KeyPad::DPAD_RIGHT, Button::Right),
        (KeyPad::CPAD_RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, button)| mask | button.bit());
    let pad = Pad {
        held,
        ..Pad::default()
    };
    pad.for_menu(triangle_leaves).held
}

/// What the picture just shown ended the wait for, and the memory left with it.
fn stamp(link: &mut link::Link, awaited: &mut Option<(&str, u64)>) {
    let Some((what, since)) = awaited.take() else {
        return;
    };
    link.line(&format!("{what}: {:.0} ms", ms((now() - since) as f64)));
    for line in machine::memory() {
        link.line(&line);
    }
    link.save();
}

fn run(
    apt: &Apt,
    hid: &mut Hid,
    link: &mut link::Link,
    mut screen: gpu::Gpu,
    root: &str,
    started: u64,
) -> Result<(), String> {
    // A test build that carries its data: it opens on the data's first entries, whatever the
    // card kept.
    let testing = ROMFS.testing(root);
    // ZR takes a picture, in a test build made for playing too when it carries a `shots` file;
    // with ZL held it takes the right eye.
    let pictures = testing || ROMFS.given("shots");
    let mut options = if testing {
        Options::default()
    } else {
        picks::options()
    };
    let mut offer = offer(root, options.language.as_deref())?;
    println!("loading...");
    // The desktop's race is flown again only when asked: it costs a second load.
    let compare = ROMFS.given("compare");
    let mut report = match compare {
        true => {
            // The words are root's; the desktop's race beside them is data.
            let recording =
                std::fs::read(format!("{root}field.bin")).map_err(|e| format!("field.bin: {e}"))?;
            check(apt, &offer, &recording)?
        }
        false => Vec::new(),
    };
    let opening = if testing {
        let mut pick = offer.first();
        // A test file: the MODE row's word for the race a test build opens on.
        if let Some(mode) = ROMFS.read("mode") {
            pick.mode = mode.trim().to_owned();
        }
        pick
    } else {
        picks::opening(&offer)
    };
    // A test file: the autopilot's races are filed, in a file of their own.
    let test_records = ROMFS.given("testrecords");
    let (mut keeper, kept_lines) = records::Keeper::open(testing, test_records);
    report.extend(kept_lines);
    let mut unlocks = reveal::Reveal::new(keeper.store());
    saver::begin(offer.title());
    // A test build made with an `unlockall` file locks nothing, as `--unlock-all` does.
    oag_raceplay::campaign::unlock::set_unlock_all(ROMFS.given("unlockall"));
    let (locks, unread) = Locks::read("disc", offer.title());
    report.extend(unread);
    let shown = locks.offer(&offer, &keeper.store(), &opening.class);
    if nothing_to_race(&shown) {
        report.push(NOTHING_TO_RACE.to_owned());
    }
    // A test build's race is named by its files and flies any circuit.
    let opening = if testing {
        opening
    } else {
        fitted(&opening, &shown)
    };
    // A marker file's run, and the desktop's race flown again, keep the test seed.
    let marked = ["autopilot", "fly", "still", "figures", "mix", "compare"]
        .iter()
        .any(|word| ROMFS.given(word));
    let dealer = Dealer {
        fixed: testing || marked,
    };
    // A marker file's run starts on the grid; a `flyby` file asks for the flight before it.
    let flyby = !marked || ROMFS.given("flyby");
    // A test file: a number of ticks whose sound is written to a file instead of played.
    let mix: Option<u32> = ROMFS
        .read("mix")
        .and_then(|ticks| ticks.trim().parse().ok());
    let mut reloads: u32 = ROMFS
        .read("reload")
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0);
    // A test file starts the figures by itself; a number in it shortens the passes.
    let asked = ROMFS.read("figures");
    let figures = asked.is_some();
    let pass_ticks = asked
        .and_then(|ticks| ticks.trim().parse().ok())
        .unwrap_or(PASS_TICKS);
    // A test file that runs the race skips the menu.
    let scripted = figures || ["fly", "still"].iter().any(|word| ROMFS.given(word));
    let mut disc = menu_gpu::disc_front(offer.title(), options.language.as_deref(), &mut report);
    let mut player = if testing {
        Player::default()
    } else {
        picks::player()
    };
    if let Some(shell) = &mut disc {
        menu_gpu::tag(shell, &player, offer.title());
    }
    // A race is loaded as it starts. What starts with the program, and a menu that is drawn
    // over one, has it from here; a test build keeps it behind the menu.
    let mut keeps_race = testing || menu_gpu::needs_race(disc.as_ref());
    let mut race = None;
    if keeps_race || scripted || mix.is_some() || reloads > 0 {
        let mut first = choice(&opening, &offer);
        dealer.start(&mut first, now());
        // Flown straight from the program's start: a load the desktop shows its screen for.
        if scripted && let Some(shell) = &disc {
            let seed = if dealer.fixed { 3 } else { now() };
            if let Err(why) = loading::show(&mut screen, shell, &first, seed, 0.0) {
                report.push(format!("no loading screen: {why}"));
            }
        }
        let mut session = Session::of(&offer, &opening, first)?;
        keeper.chase(&mut session.field);
        report.push(format!(
            "loaded in {:.0} ms, speed plans {:.0} ms",
            session.took.0, session.took.1
        ));
        loaded::load(&mut screen, &mut race, session)?;
        if let Some(Loaded { world, .. }) = &race {
            report.extend(world.notes.iter().cloned());
        }
    }
    // The picks of the race last started, the menu's once that race is gone.
    let mut last_pick = opening;
    let mut menu_pages = match &disc {
        Some(shell) => Some(menu_gpu::Pages::new(shell).ok_or("out of memory for the menu")?),
        None => None,
    };
    let mut left_in_flight = false;
    let mut audio = sound::Audio::open(root, mix.is_some());
    report.push(audio.line().to_owned());
    report.extend(audio.music_line());
    audio.set_mix(&options.audio);
    if let Some(Loaded { session, .. }) = &mut race {
        report.extend(audio.load(session));
        apply_options(&options, session, &mut audio);
        if flyby {
            session.field.play_flyby();
        }
        if let Some(ticks) = mix {
            report.push(audio.mix_test(session, ticks)?);
        }
    }
    report.extend(machine::memory());
    if offer.tuning.0.is_empty() {
        report.push("no weapon-mods.txt values: the disc's own weapon numbers".to_owned());
    }
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    let mut left_out = 0;
    println!("\x1b[2J\x1b[H{}", report.join("\n"));
    let sound = audio.line().to_owned();
    println!("{sound}");
    println!("\n{}", menu_help(testing));
    if words::ON {
        println!("{}", words::MARK);
        link.line(words::MARK);
    }
    println!(
        "version {VERSION}, PC {}",
        if link.connected() {
            "listening"
        } else {
            "not listening"
        }
    );
    link.line(&format!("== race {VERSION} =="));
    link.line(&sound);
    for line in &report {
        link.line(line);
    }
    link.save();
    if !ROMFS.given("serial") && !screen.overlapped() {
        return Err("no memory for a second command buffer".to_owned());
    }
    let mut last = now();
    let mut owed = 0.0_f64;
    let tick_seconds = f64::from(TICK_SECONDS);
    let mut frames = 0_u32;
    let mut line = String::new();
    let mut meter = meter::Meter::default();
    let mut races = figures::Races::default();
    let mut pass = figures.then(|| {
        if let Some(race) = &mut race {
            fly_itself(&mut race.session);
        }
        Pass {
            plans: variant::plans(),
            at: 0,
            ticks: 0,
            meter: meter::Meter::default(),
            results: Vec::new(),
        }
    });
    last = now();
    let mut frame = meter::Frame::default();
    let mut lower = Lower::new(ROMFS.given("lowertext"));
    // Pictures of the learning message given to the screen so far.
    let mut said = 0_u32;
    // A test file: every race started flies itself, to reach its result.
    let autopilot = ROMFS.given("autopilot");
    let mut menu = if scripted {
        None
    } else {
        // Asked only of someone at the console: never of a run a marker file drives.
        let ask = !testing && !autopilot && mix.is_none() && !compare;
        Some(front(
            &offer,
            (&locks, &keeper.store()),
            (&last_pick, race.as_ref().map(|race| &race.session)),
            disc.as_ref(),
            &options,
            (&player, ask),
        )?)
    };
    // A test build shows the boot notice only when it carries a `notice` file.
    let mut warning = BootWarning::new(
        disc.as_ref().and_then(|shell| shell.warning.as_ref()),
        (!testing && !marked) || ROMFS.given("notice"),
        disc.as_ref()
            .is_some_and(|shell| picks::dismissed(&storage_warning::dismiss_key(shell.title.name))),
    );
    // Where the player is: the steps are shared with the other port.
    let mut flow = match menu {
        Some(_) => Flow::default(),
        None => Flow::at(Step::Race),
    };
    let mut menu_input = Input::default();
    let mut menu_nav = MenuNav::default();
    // `RACE CAMPAIGN`'s screens while they are up, and the cell a campaign race was taken from.
    let mut campaign: Option<campaign::Screens> = None;
    // `Track Creation` and `Team Selection` between START and the race.
    let mut racebox: Option<racebox::RaceBox> = None;
    if n3ds_drive::menu::pages_pick_circuit_and_team(offer.title())
        && disc.is_some()
        && !racebox::converted()
    {
        link.line(
            "the data holds no Track Select: convert it again; the RACE page picks circuit and team",
        );
    }
    let mut grid_cell: Option<String> = None;
    // The disc's results screens over a finished race.
    let mut board: Option<Finished> = None;
    let mut stand_in = screens::StandIn::default();
    let mut pages = finished::read_pages(&offer, disc.as_ref(), &mut |line| link.line(line));
    // The disc's pause page, where the data folder has the menu's extract.
    let mut disc_pause: Option<(Pause, Naming)> = None;
    let mut view_pick = ViewPick::new(options.graphics.camera_view);
    let mut pause_trees = shell::PauseTrees::default();
    let mut touched = now();
    // A test file runs ticks before the first frame: `fly_test`.
    if let Some(asked) = ROMFS.read("fly")
        && let Some(race) = &mut race
    {
        fly_test(&mut race.session, &asked);
        last = now();
    }
    // Test files: the race stands still after `fly`, and the 3D slider is forced.
    let still = ROMFS.given("still");
    let depth: Option<f32> = ROMFS
        .read("depth")
        .and_then(|depth| depth.trim().parse().ok());
    // Test files: every picture is this many ticks after the last, whatever it took, and a
    // figures pass writes what each picture took to `trace.tsv`.
    let step: Option<u32> = ROMFS.read("step").and_then(|step| step.trim().parse().ok());
    let mut trace = ROMFS.given("trace").then(|| meter::TRACE_HEAD.to_owned());
    // A test file: one of the benchmark's changes, held.
    let fixed = ROMFS
        .read("variant")
        .and_then(|name| Variant::named(&name))
        .filter(|&v| v != Variant::Low16 || screen.make_low())
        .unwrap_or(Variant::Now);
    let twice = ROMFS.given("twice");
    let ticks_a_second = f64::from(ctru_sys::SYSCLOCK_ARM11);
    // What the next picture ends the wait for, and since when.
    let mut awaited: Option<(&str, u64)> = Some(("program start", started));
    while apt.main_loop() {
        let pad_buttons = buttons::menu_buttons(&options, offer.title());
        let leaves = pad_buttons.back == Prompt::Triangle;
        if let Some(shell) = &mut disc {
            shell.glyph_swap = pad_buttons.glyph_swap;
        }
        let names = buttons::button_names(pad_buttons);
        if let Some(shown_menu) = &mut menu {
            shown_menu.set_button_names(names);
        }
        if let Some((_, naming)) = &mut disc_pause {
            naming.set_button_names(names);
        }
        // SAFETY: reads the slider's position, 0 to 1.
        let slider = unsafe { ctru_sys::osGet3DSliderState() };
        // A figures pass chooses the eyes itself, unless the test file does.
        let slider = depth.unwrap_or(
            pass.as_ref()
                .map_or(slider, |pass| pass.plans[pass.at].slider),
        );
        let plan = pass.as_ref().map(|pass| pass.plans[pass.at]);
        let variant = plan.map_or(fixed, |plan| plan.variant);
        if let Some(race) = &mut race {
            race.world.variant = variant;
            race.world.twice = plan.map_or(twice, |plan| plan.twice);
        }
        screen.bench = gpu::Bench {
            tiny: variant == Variant::Vertex,
            low: variant == Variant::Low16,
            early: variant == Variant::Early,
        };

        // Fixed ticks: a late frame runs two, never a longer one.
        let at = now();
        hid.scan_input();
        let down = hid.keys_down();
        for line in saver::frame() {
            link.line(&line);
        }
        let finished = race
            .as_ref()
            .is_some_and(|race| race.session.field.race.core.results().is_some());
        if finished {
            flow.finished();
        }
        if menu.is_none()
            && pass.is_none()
            && let Some(Loaded { session, .. }) = &mut race
            && session.field.race.core.sim.finished()
        {
            keeper.file(&mut session.field);
        }
        let disc_screens = finished::has(disc.as_ref(), pages.as_ref());
        let mut command = None;
        if menu.is_none()
            && !finished
            && down.contains(KeyPad::SELECT)
            && let Some(Loaded { session, .. }) = &mut race
        {
            session.look_from(session.field.race.camera_view().next());
        }
        let mut start = None;
        let mut begun = false;
        let mut relanguaged = None;
        let mut cell_race = None;
        let warned = warning.is_some();
        if let Some(up) = &mut warning {
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            if let Some(answer) = up.update(&mut menu_input) {
                warning = None;
                if let Some(shell) = &disc
                    && let Some(key) = n3ds_drive::warning::to_remember(answer, shell.title.name)
                {
                    picks::dismiss(key);
                }
            }
        }
        // A failed save is asked about in the menus only: a race shows the line.
        let asking = match (&menu, &disc) {
            (Some(shown_menu), Some(shell)) if !warned => saver::ask(
                !shown_menu.naming().is_open() && shown_menu.reading().is_none(),
                &shell.strings,
                &mut menu_input,
                menu_held(hid.keys_held(), leaves),
            ),
            _ => false,
        };
        if warned || asking {
        } else if unlocks.up() {
            // Ahead of the menu: the START that turns a page must not end the program.
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            let start = down.contains(KeyPad::START);
            unlocks.press(&mut menu_input, start, &mut screen, &mut menu_pages);
            touched = at;
        } else if let Some(screens) = &mut campaign {
            if down.contains(KeyPad::START) {
                if let Some(screens) = campaign.take() {
                    screens.close(&mut keeper, &mut menu_pages);
                }
                break;
            }
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let outcome = match (&menu, &disc) {
                (Some(shown_menu), Some(shell)) => {
                    let hulls_of = |team: &str| shown_menu.hulls(team);
                    let host = campaign::Host {
                        shell,
                        offer: &offer,
                        locks: &locks,
                        pick: shown_menu.pick(),
                        keeper: &keeper,
                        hulls_of: &hulls_of,
                        skins_of: &|team, mode| shown_menu.skins(team, mode),
                    };
                    let (asked, mut lines) =
                        screens.update(&mut menu_input, &host, &mut menu_pages);
                    if matches!(asked, Asked::Stay) {
                        lines.extend(screens.turn_ship(&host, &mut screen, &mut menu_pages));
                    }
                    for line in lines {
                        link.line(&line);
                    }
                    asked
                }
                _ => Asked::Closed,
            };
            if let Asked::Browsed(chosen) = &outcome
                && let Some(shown_menu) = &mut menu
            {
                shown_menu.pick_team(chosen);
            }
            if !matches!(outcome, Asked::Stay | Asked::Browsed(_))
                && let Some(screens) = campaign.take()
            {
                // The screens go with their ship, which the last picture may still read.
                screen.settle();
                screens.close(&mut keeper, &mut menu_pages);
            }
            if let Asked::Race {
                cell,
                difficulty,
                chosen,
            } = outcome
            {
                if let (Some(chosen), Some(shown_menu)) = (chosen, &mut menu) {
                    shown_menu.pick_team(&chosen);
                }
                let pick = menu.as_ref().map_or(&last_pick, Front::pick);
                match cell_choice(pick, &offer, &cell, difficulty) {
                    Ok(race) => {
                        // Pure's race ends on the menu: there is no grid to return to.
                        grid_cell = offer
                            .title()
                            .campaign
                            .list_entry
                            .is_none()
                            .then(|| cell.name.clone());
                        start = Some(pick.clone());
                        cell_race = Some(race);
                        flow.press(Press::Start);
                    }
                    Err(error) => link.line(&error),
                }
            }
        } else if let Some(pages_up) = &mut racebox {
            if down.contains(KeyPad::START) {
                break;
            }
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let asked = match (&mut menu, &disc) {
                (Some(shown_menu), Some(shell)) => {
                    let host = racebox::Host {
                        shell,
                        offer: &offer,
                        locks: &locks,
                        keeper: &keeper,
                    };
                    let (asked, mut lines) = pages_up.update(
                        &mut menu_input,
                        &host,
                        shown_menu,
                        &mut screen,
                        &mut menu_pages,
                    );
                    if matches!(asked, racebox::Asked::Stay) {
                        lines.extend(pages_up.show(&host, &mut screen, &mut menu_pages));
                    }
                    for line in lines {
                        link.line(&line);
                    }
                    asked
                }
                _ => racebox::Asked::Closed,
            };
            if !matches!(asked, racebox::Asked::Stay)
                && let Some(pages_up) = racebox.take()
            {
                // The pages go with their pictures, which the last one may still read.
                screen.settle();
                pages_up.close(&mut menu_pages);
                if let Some(shown_menu) = &menu {
                    last_pick = shown_menu.pick().clone();
                    if !testing {
                        picks::keep(offer.title(), &last_pick, &options);
                    }
                    if matches!(asked, racebox::Asked::Race) {
                        start = Some(last_pick.clone());
                        grid_cell = None;
                        flow.press(Press::Start);
                    }
                }
            }
        } else if let Some(shown_menu) = &mut menu {
            let naming = shown_menu.naming().is_open();
            if down.contains(KeyPad::START) && !naming {
                break;
            }
            let mut held = menu_held(hid.keys_held(), leaves);
            // A prompt takes START as the desktop's does; on the menu it leaves the program.
            if naming && hid.keys_held().contains(KeyPad::START) {
                held |= Button::Start.bit();
            }
            menu_nav.feed(TICK_SECONDS, held, &mut menu_input);
            let face = disc
                .as_ref()
                .and_then(|shell| n3ds_drive::licences::face(&shell.atlases, shell.body_role));
            let face = face.or_else(|| {
                race.as_ref()
                    .map(|race| &race.session.field.hud.default_font)
            });
            start = face.and_then(|face| shown_menu.update(&mut menu_input, face));
            if let Some(changed) = shown_menu.take_language() {
                relanguaged = Some((changed, shown_menu.menu_mut().trail()));
            }
            if let Some(changed) = shown_menu.take_player() {
                player = changed;
                if let Some(shell) = &mut disc {
                    menu_gpu::tag(shell, &player, offer.title());
                }
                if !testing {
                    picks::keep_player(&player);
                }
            }
            if let Some(changed) = shown_menu.take_options() {
                options = changed;
                // A volume changed in the menu is heard in the menu.
                audio.set_mix(&options.audio);
                if !testing {
                    picks::keep(offer.title(), &last_pick, &options);
                }
            }
            // START leads through the disc's pages to the race, where the data holds them.
            if start.is_some()
                && n3ds_drive::menu::pages_pick_circuit_and_team(offer.title())
                && racebox::converted()
                && let Some(shell) = &disc
            {
                let host = racebox::Host {
                    shell,
                    offer: &offer,
                    locks: &locks,
                    keeper: &keeper,
                };
                match racebox::RaceBox::open(&host, shown_menu, &mut menu_pages) {
                    Ok((mut opened, lines)) => {
                        start = None;
                        for line in lines {
                            link.line(&line);
                        }
                        for line in opened.show(&host, &mut screen, &mut menu_pages) {
                            link.line(&line);
                        }
                        racebox = Some(opened);
                        for line in machine::memory() {
                            link.line(&line);
                        }
                    }
                    Err(error) => link.line(&error),
                }
                link.save();
            }
            if start.is_some() {
                flow.press(Press::Start);
                grid_cell = None;
            }
            if shown_menu.take_campaign()
                && let Some(shell) = &disc
            {
                match campaign::Screens::open(
                    shell,
                    &keeper,
                    &offer,
                    shown_menu.pick(),
                    None,
                    &mut menu_pages,
                ) {
                    Ok((screens, lines)) => {
                        campaign = Some(screens);
                        for line in lines {
                            link.line(&line);
                        }
                        for line in machine::memory() {
                            link.line(&line);
                        }
                    }
                    Err(error) => {
                        println!("{error}");
                        link.line(&error);
                    }
                }
                link.save();
                menu_nav.feed(
                    TICK_SECONDS,
                    menu_held(hid.keys_held(), leaves),
                    &mut menu_input,
                );
                touched = at;
            }
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let idle = ms((at - touched) as f64) >= IDLE_SECONDS * 1e3;
            if testing && ((down.contains(KeyPad::Y) && !naming) || idle) {
                menu = None;
                flow.press(Press::Start);
                flow.loaded();
                if let Some(race) = &mut race {
                    fly_itself(&mut race.session);
                }
                begun = true;
                pass = Some(Pass {
                    plans: variant::plans(),
                    at: 0,
                    ticks: 0,
                    meter: meter::Meter::default(),
                    results: Vec::new(),
                });
            }
        } else if pass.is_none() && race.as_ref().is_some_and(|race| !race.session.ready()) {
            // The race has not started: nothing to pause or restart.
        } else if down.contains(KeyPad::START) && pass.is_some() {
            break;
        } else if flow.step() == Step::Results {
            // The disc's results pages take their presses below.
            if !disc_screens {
                if down.contains(KeyPad::START) {
                    command = flow.press(Press::Start);
                } else if down.contains(KeyPad::A) {
                    command = flow.press(Press::Confirm);
                }
            }
        } else if down.contains(KeyPad::START) && disc_pause.is_none() {
            command = flow.press(Press::Start);
            if command == Some(Command::Pause)
                && let Some(shell) = &disc
                && let Some(Loaded { session, .. }) = &race
            {
                let mode = session.field.race.core.sim.world.mode().name();
                disc_pause = pause_trees
                    .menu(
                        &machine::menu_support(),
                        &shell.strings,
                        shell.title,
                        mode,
                        offer.language.as_deref().unwrap_or_default(),
                    )
                    .ok()
                    .map(|mut menu| {
                        buttons::relabel(&mut menu);
                        let naming = naming(&player, shell.names.clone(), pad_buttons);
                        let screens = shell
                            .title
                            .pause_menu
                            .and_then(|table| shell.pause_screens.for_mode(table, mode));
                        let (pause, taken) = Pause::open(
                            menu,
                            &mut options,
                            &mut view_pick,
                            session.field.race.camera_view(),
                            shell.title,
                        );
                        if taken && !testing {
                            picks::keep(offer.title(), &last_pick, &options);
                        }
                        (pause.with_screens(screens), naming)
                    });
                // What is held as START is pressed is not a press on the page.
                menu_nav.feed(
                    TICK_SECONDS,
                    menu_held(hid.keys_held(), leaves),
                    &mut menu_input,
                );
            }
        } else if let (true, Some((page, naming)), Some(shell)) =
            (flow.paused(), &mut disc_pause, &mut disc)
        {
            let keys = hid.keys_held();
            let mut held = menu_held(keys, leaves);
            // The delete the name prompt names.
            if naming.is_open() && keys.contains(KeyPad::Y) {
                held |= Button::Square.bit();
            }
            menu_nav.feed(TICK_SECONDS, held, &mut menu_input);
            let asked = page.update(
                &mut menu_input,
                down.contains(KeyPad::START),
                naming,
                &mut options,
                shell.title,
                &shell.strings,
            );
            if asked.changed {
                audio.set_mix(&options.audio);
                if let Some(Loaded { session, .. }) = &mut race {
                    session.field.follow_display(&options.display);
                }
                let mix = &options.audio;
                link.line(&format!(
                    "mix: music {} sfx {} speech {} order {}",
                    mix.music_volume, mix.sfx_volume, mix.speech_volume, mix.music_order
                ));
            }
            if let Some(changed) = naming.take_changed() {
                player = changed;
                menu_gpu::tag(shell, &player, offer.title());
                if !testing {
                    picks::keep_player(&player);
                }
            }
            if asked.write && !testing {
                picks::keep(offer.title(), &last_pick, &options);
            }
            if asked.restart {
                command = flow.choose(flow::Pause::Restart);
            } else if asked.quit {
                command = flow.choose(flow::Pause::Quit);
            } else if asked.resume {
                command = flow.press(Press::Back);
            }
        } else if flow.paused() {
            let press = [
                (KeyPad::DPAD_UP | KeyPad::CPAD_UP, Press::Up),
                (KeyPad::DPAD_DOWN | KeyPad::CPAD_DOWN, Press::Down),
                (KeyPad::B, Press::Back),
                (KeyPad::A, Press::Confirm),
            ]
            .into_iter()
            .find(|&(keys, _)| down.intersects(keys));
            if let Some((_, press)) = press {
                command = flow.press(press);
            }
        }
        if !flow.paused()
            && let Some((mut page, _)) = disc_pause.take()
        {
            // The race goes on with what the page left.
            if let Some(Loaded { session, .. }) = &mut race {
                session.field.take_live_choices(&options);
            }
            if page.take_unwritten() && !testing {
                picks::keep(offer.title(), &last_pick, &options);
            }
        }
        // A write can take 200 ms: only where the race stands still.
        if menu.is_none()
            && (flow.paused() || finished || command == Some(Command::Leave))
            && let Some(Loaded { session, .. }) = &race
            && let Some(view) = view_pick.taken(session.field.race.camera_view())
        {
            options.graphics.camera_view = view;
            if !testing {
                picks::keep(offer.title(), &last_pick, &options);
            }
        }
        if let Some(shell) = &disc
            && flow.step() == Step::Results
            && menu.is_none()
            && pass.is_none()
            && disc_screens
            && let Some(Loaded { session, .. }) = &mut race
        {
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            match &mut board {
                // What is held as the line is crossed is not a press on the table.
                None => board = Some(Finished::of(&session.field, shell, pages.as_ref())),
                Some(shown) => {
                    shown.advance((ms((at - last) as f64) / 1e3) as f32);
                    let pressed = down.contains(KeyPad::START);
                    shown.spectate(&mut session.field, &mut menu_input);
                    let chosen = shown.press(&session.field, shell, &mut menu_input, pressed);
                    if chosen.again {
                        command = Some(flow.again());
                    } else if chosen.leave {
                        command = Some(flow.leave());
                    } else if chosen.next {
                        // The race starts as one picked in the menu does.
                        flow.again();
                        if let Some(leg) = session.field.next_leg() {
                            cell_race = Some(leg);
                            start = Some(last_pick.clone());
                        } else {
                            let shown = locks.offer(&offer, &keeper.store(), &last_pick.class);
                            start = Some(finished::next(&shown, &last_pick));
                        }
                    }
                }
            }
        } else {
            if board.as_ref().is_some_and(Finished::holds_a_model) {
                screen.settle();
            }
            board = None;
        }
        if let Some((changed, trail)) = relanguaged {
            // The disc's pages, faces and words again in the new language, the player left
            // standing on the row.
            options = changed;
            if !testing {
                picks::keep(offer.title(), &last_pick, &options);
            }
            offer = self::offer(root, options.language.as_deref())?;
            let mut lines = Vec::new();
            menu_pages = None;
            disc = menu_gpu::disc_front(offer.title(), options.language.as_deref(), &mut lines);
            if let Some(shell) = &mut disc {
                menu_gpu::tag(shell, &player, offer.title());
                menu_pages = Some(menu_gpu::Pages::new(shell).ok_or("out of memory for the menu")?);
            }
            for line in &lines {
                link.line(line);
            }
            pages = finished::read_pages(&offer, disc.as_ref(), &mut |line| link.line(line));
            // Pages that no longer load leave a menu that is drawn over a race.
            keeps_race = testing || menu_gpu::needs_race(disc.as_ref());
            if keeps_race && race.is_none() {
                let mut first = choice(&last_pick, &offer);
                dealer.start(&mut first, now());
                let mut session = Session::of(&offer, &last_pick, first)?;
                keeper.chase(&mut session.field);
                for line in audio.load(&mut session) {
                    link.line(&line);
                }
                apply_options(&options, &mut session, &mut audio);
                loaded::load(&mut screen, &mut race, session)?;
            }
            let mut shown_menu = front(
                &offer,
                (&locks, &keeper.store()),
                (&last_pick, race.as_ref().map(|race| &race.session)),
                disc.as_ref(),
                &options,
                (&player, false),
            )?;
            shown_menu.menu_mut().restore_trail(&trail);
            menu = Some(shown_menu);
            (last, owed) = (now(), 0.0);
        }
        let restart = command == Some(Command::Restart);
        let open_menu = command == Some(Command::Leave);
        if open_menu {
            awaited = Some(("quit to menu", at));
        }
        let mut passed = (at - last) as f64 / ticks_a_second;
        last = at;
        if begun {
            (last, owed, passed) = (now(), 0.0, tick_seconds);
        }
        if open_menu {
            // A flight left half flown starts over, though its world has not ticked.
            left_in_flight = race
                .as_ref()
                .is_some_and(|race| race.session.field.race.intro_to_play());
            let flown = race.as_mut().map(|Loaded { session, .. }| {
                keeper.file(&mut session.field);
                session.choice.class.clone()
            });
            if !keeps_race {
                board = None;
                loaded::release(&mut screen, &mut race);
            }
            // What A opens the menu with is not the menu's press.
            menu_nav.feed(
                TICK_SECONDS,
                menu_held(hid.keys_held(), leaves),
                &mut menu_input,
            );
            menu = Some(front(
                &offer,
                (&locks, &keeper.store()),
                (&last_pick, race.as_ref().map(|race| &race.session)),
                disc.as_ref(),
                &options,
                (&player, false),
            )?);
            touched = at;
            println!("\x1b[2J\x1b[H{sound}\n{}", menu_help(testing));
            lower.clear();
            // RETURN TO GRID: the screens again, on the cell that was flown.
            if let (Some(cell), Some(shell)) = (grid_cell.take(), &disc) {
                let pick = menu.as_ref().map_or(&last_pick, Front::pick);
                match campaign::Screens::open(
                    shell,
                    &keeper,
                    &offer,
                    pick,
                    Some(&cell),
                    &mut menu_pages,
                ) {
                    Ok((screens, _)) => campaign = Some(screens),
                    Err(error) => link.line(&error),
                }
            }
            if let Some(class) = flown
                && let Some(line) =
                    unlocks.returned(disc.as_ref(), keeper.store(), &class, &mut menu_pages)
            {
                link.line(&line);
                link.save();
            }
        }
        let started = start.is_some();
        if started {
            awaited = Some(("menu to race", at));
        }
        let fresh = started || restart;
        let mut restart = restart;
        if let Some(pick) = start {
            if let Some(changed) = menu.as_mut().and_then(|menu| menu.flush_options()) {
                options = changed;
            }
            menu = None;
            if !testing {
                picks::keep(offer.title(), &pick, &options);
            }
            let other = cell_race.is_some()
                || race.as_ref().is_none_or(|race| {
                    race.session.choice.cell.is_some()
                        || pick != race.session.pick
                        || offer.language != race.session.language
                        || options.display.hud_style != race.session.choice.hud_style
                });
            // A race that has run starts again; an untouched grid is the race itself.
            restart = other
                || std::mem::take(&mut left_in_flight)
                || race
                    .as_ref()
                    .is_some_and(|race| race.session.field.race.core.sim.world.tick > 0);
            if other {
                println!("\x1b[2J\x1b[Hloading...");
                audio.stop();
                let mut choice = cell_race
                    .take()
                    .unwrap_or_else(|| self::choice(&pick, &offer));
                choice.hud_style.clone_from(&options.display.hud_style);
                if choice.later_leg() {
                    dealer.again(&mut choice, now());
                } else {
                    dealer.start(&mut choice, now());
                }
                if let Some(shell) = &disc {
                    let seed = if dealer.fixed { 3 } else { now() };
                    if let Err(why) = loading::show(&mut screen, shell, &choice, seed, slider) {
                        link.line(&format!("no loading screen: {why}"));
                    }
                }
                let mut session = Session::of(&offer, &pick, choice)?;
                keeper.chase(&mut session.field);
                for line in audio.load(&mut session) {
                    link.line(&line);
                }
                link.line(&format!(
                    "{pick:?}: loaded in {:.0} ms, speed plans {:.0} ms",
                    session.took.0, session.took.1
                ));
                // Before the race's pictures take their room; a failure is told at the pause.
                if let Some(shell) = &disc {
                    let _ = pause_trees.ready(
                        &machine::menu_support(),
                        &shell.strings,
                        shell.title,
                        session.field.race.core.sim.world.mode().name(),
                        offer.language.as_deref().unwrap_or_default(),
                    );
                }
                loaded::load(&mut screen, &mut race, session)?;
                restart = false;
                for line in machine::memory() {
                    link.line(&line);
                }
                link.save();
                println!("\x1b[2J");
                if let Some(Loaded { session, .. }) = &race {
                    lower.load(session, &offer, (disc.as_ref(), pages.as_deref()));
                }
                (last, owed, passed) = (now(), 0.0, tick_seconds);
            }
            last_pick = pick;
        }
        if restart && let Some(Loaded { session, .. }) = &mut race {
            link.save();
            println!("\x1b[2J\x1b[Hloading...");
            audio.stop();
            let mut again = session.choice.clone();
            // A race started from the menu is a new one; RESTART RACE and RACE AGAIN keep
            // the field.
            if started {
                dealer.start(&mut again, now());
            } else {
                dealer.again(&mut again, now());
            }
            *session = Session::of(&offer, &session.pick.clone(), again)?;
            if flyby {
                session.field.play_flyby();
            }
            keeper.chase(&mut session.field);
            for line in audio.load(session) {
                link.line(&line);
            }
            println!("\x1b[2J");
            lower.load(session, &offer, (disc.as_ref(), pages.as_deref()));
            (last, owed, passed) = (now(), 0.0, tick_seconds);
        }
        if fresh && let Some(Loaded { session, world }) = &mut race {
            for note in &world.notes {
                link.line(note);
            }
            link.line(&format!(
                "race {} seed {} roster {}",
                session.choice.track,
                session.choice.seed,
                session.choice.roster()
            ));
            link.save();
            // The finished race's screen is not over the new one's first picture.
            board = None;
            apply_options(&options, session, &mut audio);
            if flyby {
                session.field.play_flyby();
            }
            view_pick = ViewPick::new(options.graphics.camera_view);
            flow.loaded();
            // In a test build, ZL held as a race begins runs it silent.
            let off = testing && hid.keys_held().contains(KeyPad::ZL);
            audio.begin(off, session);
        }
        if fresh
            && autopilot
            && let Some(Loaded { session, .. }) = &mut race
        {
            if !test_records {
                session.field.leave_no_record();
            }
            session.field.race.core.sim.set_autopilot(true);
        }
        let (x, y) = hid.circlepad_position();
        let keys = hid.keys_held();
        let pad = Pad {
            held: held(keys),
            x,
            y,
            brake: false,
        };
        // A build that takes pictures keeps ZL and ZR for its own keys, below.
        let pad = if pictures {
            pad
        } else {
            let (zl, zr) = (keys.contains(KeyPad::ZL), keys.contains(KeyPad::ZR));
            pad.with_triggers(options.trigger_mode(), zl, zr)
        };
        frame.whole = (passed * 1e3) as f32;
        if (passed - tick_seconds).abs() < 0.002 {
            passed = tick_seconds;
        }
        owed = step.map_or(owed + passed, |step| f64::from(step) * tick_seconds);
        // This project's driver has the circuit to learn before the first tick: a picture
        // saying so goes up first.
        let learning = menu.is_none()
            && pass.is_none()
            && race.as_ref().is_some_and(|race| !race.session.ready());
        // A paused race is owed nothing when it goes on.
        if learning || flow.paused() || menu.is_some() || still {
            owed = 0.0;
        }
        audio.follow(
            flow.paused(),
            menu.is_some(),
            race.as_ref().map(|race| &race.session),
        );
        if let Some(race) = race.as_mut() {
            audio.name_song(&mut race.session);
        }
        let steps = flow.take_log();
        for step in &steps {
            link.line(&format!("flow {step:?}"));
        }
        if !steps.is_empty() {
            link.save();
        }
        // A test file: every second the pictures are dropped and loaded again, as many
        // times as it says, to see that all is given back.
        if frames % 60 == 30 && reloads > 0 {
            reloads -= 1;
            loaded::reload(&mut screen, &mut race)?;
            report.extend(machine::memory());
            for line in machine::memory() {
                link.line(&line);
            }
        }

        let Some(Loaded { session, world }) = &mut race else {
            let before = now();
            let mut listed = match (&campaign, &mut menu, &mut disc) {
                (_, _, Some(shell)) if warning.is_some() => warning_page(warning.as_ref(), shell),
                (_, _, Some(shell)) if unlocks.up() => unlocks.list(shell),
                (Some(screens), _, Some(shell)) => screens.list(shell),
                (None, Some(shown_menu), Some(shell)) => match &racebox {
                    Some(pages_up) => pages_up.list(shell),
                    None => menu_gpu::page(shown_menu, shell),
                },
                _ => None,
            };
            if let (Some(list), Some(shell)) = (&mut listed, &disc) {
                list.extend(saver::question(&shell.skin));
            }
            if let Some(shell) = &disc {
                let footer = listed.as_deref().map(saving::footer_of).unwrap_or_default();
                lay_notice(warning.as_ref(), false, &footer, &shell.strings);
            }
            if let (Some(list), Some(shell), Some(pages)) = (&listed, &disc, &mut menu_pages) {
                pages.lay(shell, list, shell.rules);
            }
            frame = meter::Frame {
                whole: frame.whole,
                hud: ms((now() - before) as f64) as f32,
                ..meter::Frame::default()
            };
            screen.begin_frame(true);
            let ship = turned(&mut campaign, &mut racebox);
            menu_gpu::draw_alone(&mut screen, menu_pages.as_mut(), ship, slider);
            let (processing, drawing, _) = screen.end_frame(true);
            (frame.cpu, frame.gpu) = (processing, drawing);
            (frame.gpu_wait, frame.vblank_wait) = screen.waited();
            frames += 1;
            said = 0;
            stamp(link, &mut awaited);
            meter.add(frame);
            if meter.frames() >= 60 {
                let figures = meter.take();
                let draws = menu_pages.as_ref().map_or(0, menu_gpu::Pages::draws);
                let what = format!(
                    "menu eyes {} slider {slider:.2} draws {draws} v {VERSION}",
                    if slider > 0.0 { 2 } else { 1 }
                );
                link.line(&format!("{what} {figures}"));
                line.clone_from(&figures);
                report.push(format!("frame {frames} {what}: {figures}"));
                report::keep_ends(&mut report, &mut left_out);
            }
            if pictures && down.contains(KeyPad::ZR) {
                screen.settle();
                link.shot_for(hid.keys_held().contains(KeyPad::ZL), screen.both());
            }
            continue;
        };

        let before = now();
        let mut ran = 0;
        while owed >= tick_seconds - 1e-9 && ran < MOST_TICKS {
            session.tick(pad);
            audio.tick(session);
            owed -= tick_seconds;
            ran += 1;
            // What `check`'s `hash` prints for the same race, for comparing the two.
            if autopilot && session.field.race.core.sim.world.tick == 1800 {
                link.line(&format!(
                    "tick 1800 state hash {:016x}",
                    session.field.hash()
                ));
                if let Some(figures) = audio.figures() {
                    link.line(&figures);
                    report.push(figures);
                }
                link.save();
            }
        }
        if owed > tick_seconds {
            owed = 0.0;
        }
        frame.late = ran > 1;
        frame.sim = ms((now() - before) as f64) as f32;

        let before = now();
        // The scenery's clock is the race's own tick.
        let clock = session.field.race.core.sim.world.tick as f32 * TICK_SECONDS;
        world.circuit.animate(clock);
        world.weapons.animate(clock);
        if let Some(road) = &mut world.road {
            let field = &mut session.field;
            let lifts = field.road.lifts(&field.race);
            road.apply(&mut screen, world.circuit.vertices(), lifts);
        }
        world.circuit.pad_colours.clear();
        if session.weapons {
            let ready = oag_mesh::weapon_pad::ready_colour(clock);
            let left = session.field.race.core.sim.weapon_pad_refresh_left();
            world.circuit.pad_colours.extend(left.iter().map(|&left| {
                if left <= 0.0 {
                    ready
                } else {
                    oag_mesh::weapon_pad::COOLDOWN_COLOUR
                }
            }));
        }
        let seen = world.visible(session);
        let casting = now();
        world.cast_shadows(session, &seen);
        let shadowed = ms((now() - casting) as f64);
        let flaming = now();
        let wrecks = &world.wrecks;
        world.flame.lay(
            &session.field.race,
            &session.camera(),
            &seen.craft,
            |slot| wrecks.get(slot).is_some_and(Option::is_some),
        );
        world.hit_static.lay(&session.field.race);
        panel::Panel::lay(&mut world.panel, &session.field);
        let flamed = ms((now() - flaming) as f64);
        frame.fx = flamed as f32;
        let strings = &session.field.hud.strings;
        let mut listed = None;
        // A results page takes no pen rule, as in the desktop's window.
        let mut results_listed = false;
        if let (Some(up), Some(shell)) = (&warning, &disc) {
            listed = warning_page(Some(up), shell);
        } else if let (true, Some(shell)) = (unlocks.up(), &disc) {
            listed = unlocks.list(shell);
        } else if learning {
            listed = disc.as_ref().and_then(menu_gpu::learning_page);
        } else if let (Some(screens), Some(shell)) = (&campaign, &mut disc) {
            listed = screens.list(shell);
        } else if let (Some(pages_up), Some(shell)) = (&racebox, &mut disc) {
            listed = pages_up.list(shell);
        } else if let (Some(shown_menu), Some(shell)) = (&mut menu, &mut disc) {
            listed = menu_gpu::page(shown_menu, shell);
        } else if let (true, Some((page, naming)), Some(shell)) =
            (flow.paused(), &mut disc_pause, &mut disc)
        {
            listed = menu_gpu::pause_page(page, shell);
            if let Some(list) = &mut listed {
                list.extend(naming.draw(&shell.skin));
            }
        } else if let (Some(shown), Some(shell)) = (&board, &mut disc) {
            listed = shown.list(shell);
            results_listed = true;
        }
        let results = session.field.race.core.results();
        let tabled =
            listed.is_none() && !learning && menu.is_none() && !flow.paused() && results.is_some();
        if let Some(said) = stand_in.line(tabled) {
            link.line(said);
        }
        let overlay: Option<Overlay> = if listed.is_some() {
            None
        } else if learning {
            Some(screens::learning(strings))
        } else if let Some(shown_menu) = &menu {
            let face = &session.field.hud.default_font;
            Some(shown_menu.overlay(&|text| oag_ui::font::measure(face, text)))
        } else if flow.paused() {
            Some(screens::pause(strings, flow.row()))
        } else {
            results.map(|board| screens::result(strings, board, &session.field.teams))
        };
        frame.shadow = shadowed as f32;
        let laying = now();
        world.hud.lay(
            &session.field,
            overlay.as_ref(),
            menu.is_some() || learning || board.is_some(),
        );
        if menu.is_some()
            && let (Some(list), Some(shell)) = (&mut listed, &disc)
        {
            list.extend(saver::question(&shell.skin));
        }
        world.page_up = listed.is_some();
        if let (Some(list), Some(shell), Some(pages)) = (&listed, &disc, &mut menu_pages) {
            pages.lay(
                shell,
                list,
                if results_listed {
                    HudStretch::default()
                } else {
                    shell.rules
                },
            );
        }
        let racing = menu.is_none() && campaign.is_none() && racebox.is_none();
        let footer = match &listed {
            Some(list) if !racing => saving::footer_of(list),
            _ => Vec::new(),
        };
        let words = match &disc {
            Some(shell) if !racing => &shell.strings,
            _ => strings,
        };
        lay_notice(warning.as_ref(), racing, &footer, words);
        frame.hud = ms((now() - laying) as f64) as f32;
        frame.cull = ms((now() - before) as f64) as f32;
        screen.begin_frame(true);
        let cup = match (&mut board, &disc) {
            (Some(shown), Some(shell)) => {
                shown.cup(session.field.race.core.sim.world.tick, shell, &mut |line| {
                    link.line(line)
                })
            }
            _ => None,
        };
        let over = Over {
            pages: menu_pages.as_mut(),
            ship: turned(&mut campaign, &mut racebox),
            cup,
        };
        world.draw(&mut screen, session, &seen, slider, over);
        let (processing, drawing, _) = screen.end_frame(true);
        (frame.cpu, frame.gpu) = (processing, drawing);
        (frame.gpu_wait, frame.vblank_wait) = screen.waited();
        frames += 1;
        stamp(link, &mut awaited);
        // The second picture: the first has then been shown.
        said = if learning { said + 1 } else { 0 };
        if said == 2 {
            screen.settle();
            flush_and_wait();
            if let Some(why) = session.learn() {
                link.line(&format!("the speed plans were not saved: {why}"));
            }
            link.line(&format!(
                "{:?}: speed plans {:.0} ms",
                session.pick, session.took.1
            ));
            link.save();
            said = 0;
            (last, owed) = (now(), 0.0);
        }
        // The lower screen, the PC and the card; timed into the next frame's line.
        let before = now();
        meter.add(frame);
        let racing = menu.is_none() && !flow.paused() && pass.is_none();
        if let Some(block) = races.frame(session, &frame, racing, &audio) {
            for line in &block {
                link.line(line);
            }
            link.save();
        }
        let me = session.field.race.core.player_slot();
        let what = || {
            let world_ = &session.field.race.core.sim.world;
            let (calls, triangles) = world.weigh(session, &seen);
            let (fx_calls, fx_triangles) = world.flame.weight();
            format!(
                "tick {} eyes {} slider {slider:.2} pos {}/{} craft {} draws {calls} triangles {triangles} fx {fx_calls} {fx_triangles} v {VERSION}",
                world_.tick,
                if slider > 0.0 { 2 } else { 1 },
                session.field.race.core.places()[me],
                world_.ship_count,
                seen.craft.len(),
            )
        };
        if meter.frames() >= 60 {
            let figures = meter.take();
            link.line(&format!("{} {figures}", what()));
            line.clone_from(&figures);
            report.push(format!("frame {frames} {}: {figures}", what()));
            if let Some(figures) = audio.figures() {
                link.line(&figures);
                report.push(figures);
            }
            report::keep_ends(&mut report, &mut left_out);
        }
        let look = (disc.as_ref(), pages.as_deref());
        let mapped = menu.is_none() && lower.map(session, &offer, look);
        if frames % 12 == 3 && menu.is_none() && !mapped {
            let state = format!(
                "slider {slider:.2} eyes {} v {VERSION}",
                if slider > 0.0 { 2 } else { 1 }
            );
            hud(
                session,
                &line,
                &state,
                world.weigh(session, &seen),
                &mut lower.lines,
            );
            // SAFETY: the screens are open. The console's text is in cached memory.
            unsafe { ctru_sys::gfxFlushBuffers() };
        }
        if pictures && down.contains(KeyPad::ZR) {
            screen.settle();
            link.shot_for(hid.keys_held().contains(KeyPad::ZL), screen.both());
            if still {
                // Both eyes as the GPU left them, for comparing two builds.
                for eye in 0..2 {
                    let name = format!("sdmc:/oag-n3ds/eye-{eye}.raw");
                    std::fs::write(name, screen.pixels(eye)).ok();
                }
                link.save();
            }
        }
        frame.text = ms((now() - before) as f64) as f32;

        if let Some(trace) = &mut trace {
            frame.trace(session.field.race.core.sim.world.tick, trace);
        }

        let Some(passing) = &mut pass else { continue };
        passing.meter.add(frame);
        passing.ticks += ran;
        let done = session.field.race.core.sim.world.race[me].lap > 1;
        if !done && passing.ticks < pass_ticks {
            continue;
        }
        let plan = passing.plans[passing.at];
        let eyes = if slider > 0.0 { 2 } else { 1 };
        let result = format!(
            "PASS {} {eyes} eye(s){}, {} ticks, {} frames, lap done {done}: {}",
            plan.variant.name(),
            if plan.twice { " recorded twice" } else { "" },
            passing.ticks,
            passing.meter.frames(),
            passing.meter.take()
        );
        link.line(&result);
        link.save();
        if let Some(trace) = trace.take() {
            std::fs::write(TRACE, trace).ok();
        }
        passing.results.push(result);
        passing.at += 1;
        passing.ticks = 0;
        // A variant there is no video memory for is left out, and said.
        while passing.at < passing.plans.len()
            && passing.plans[passing.at].variant == Variant::Low16
            && !screen.make_low()
        {
            let result = "PASS low16: no video memory for its targets".to_owned();
            link.line(&result);
            passing.results.push(result);
            passing.at += 1;
        }
        if passing.at == passing.plans.len() {
            break;
        }
        println!("\x1b[2J\x1b[Hloading the next pass...");
        audio.stop();
        *session = Session::new(&offer, &session.pick.clone())?;
        for line in audio.load(session) {
            link.line(&line);
        }
        fly_itself(session);
        println!("\x1b[2J");
        lower.load(session, &offer, (disc.as_ref(), pages.as_deref()));
        (last, owed) = (now(), 0.0);
    }
    let in_pass = pass.is_some();
    if let Some(passing) = pass {
        for _ in 0..3 {
            link.line(&records::save_test());
        }
        link.line("figures DONE");
        link.save();
        println!(
            "\x1b[2J\x1b[H{}\n\nDONE - START quits",
            passing.results.join("\n\n")
        );
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            flush_and_wait();
        }
    }
    // Closed from the HOME menu or by the power button in a race: a leave, as the desktop's
    // window closing is.
    if menu.is_none()
        && !in_pass
        && let Some(Loaded { session, .. }) = &mut race
    {
        keeper.file(&mut session.field);
    }
    // The same for a row changed on a page the program was closed from.
    if let Some(changed) = menu.as_mut().and_then(|menu| menu.flush_options())
        && !testing
    {
        picks::keep(offer.title(), &last_pick, &changed);
    }
    for line in saver::flush() {
        link.line(&line);
        report.push(line);
    }
    report.extend(audio.figures());
    link.close();
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    Ok(())
}

/// The folder of the card to play, through the launcher where it holds several, then the
/// program on it.
fn start(
    apt: &Apt,
    hid: &mut Hid,
    link: &mut link::Link,
    base: &str,
    started: u64,
) -> Result<(), String> {
    let Some(mut screen) = gpu::Gpu::new(0x20_0000) else {
        return Err("citro3d did not start".to_owned());
    };
    let found = folders::scan(base);
    let root = match found.as_slice() {
        [] => base.to_string(),
        [only] => only.path.clone(),
        _ => match launcher::choose(apt, hid, &mut screen, link, &found)? {
            Some(at) => found[at].path.clone(),
            None => return Ok(()),
        },
    };
    std::env::set_current_dir(&root).ok();
    let ran = run(apt, hid, link, screen, &root, started);
    // A race that ends the program on an error leaves no write behind.
    saver::flush();
    ran
}

fn main() {
    let started = now();
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    machine::set_fast(true);
    oag_physics::tick_span::install(short_now);
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    let base = if !folders::scan("romfs:/").is_empty() {
        "romfs:/"
    } else {
        "sdmc:/oag-n3ds/"
    };
    let mut link = link::Link::open();
    if let Err(why) = start(&apt, &mut hid, &mut link, base, started) {
        link.line(&why);
        link.close();
        println!("{why}\nPress START to quit.");
        std::fs::write(REPORT, format!("{why}\n")).ok();
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            gfx.wait_for_vblank();
        }
    }
}
