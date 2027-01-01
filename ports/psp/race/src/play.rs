//! A player's way through: the disc's menu, a race of what was picked from the card's ISO, and
//! back. Left alone on the first menu, the recorded races run as before.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glam::Mat4;
use n3ds_drive::field::Choice;
use n3ds_drive::luck::Dealer;
use n3ds_drive::{Input, TICK_SECONDS};
use oag_core::repeat::MenuNav;
use oag_raceplay::SlotWorn;
use oag_raceplay::flow::{Flow, Press};
use oag_ui::frontend::Player;
use psp::sys::{CtrlButtons, SceCtrlLatch};

use crate::music;
use crate::pause::Pausing;
use crate::power::{self, Power};
use crate::saver;
use crate::{
    Course, MENU_SUPPORT, Picture, Report, WAIT_FRAMES, film, free, front, gu, has_word, hulls_of,
    iso, launcher, now, pad, race, recorded, scene, script, weapons,
};

/// The menu until a race is picked, then that race, and the menu again. Returns when the
/// first menu has been left alone for [`WAIT_FRAMES`], or where there is no ISO to read.
pub(crate) fn menu(report: &mut Report) {
    let (games, compressed) = iso::games(report);
    if games.is_empty() {
        let why = match compressed {
            0 => "No game found. Put a Wipeout Pulse or Pure ISO in ms0:/ISO.".into(),
            1 => "1 CSO file cannot be read. Unpack it to ISO.".into(),
            n => format!("{n} CSO files cannot be read. Unpack them to ISO."),
        };
        screen_println!("{}", why);
        report.say(why);
        return;
    }
    // Only a test build's folder with the converted race has something to run when the menu
    // is left.
    let mut idle = if n3ds_drive::words::there("field.bin") {
        WAIT_FRAMES
    } else {
        u32::MAX
    };
    let mut failed = Vec::new();
    let (mut front, source, began) = loop {
        // With one game there is nothing to choose.
        let game = if games.len() == 1 {
            games[0].clone()
        } else {
            match launcher::choose(report, &games, &failed, &mut idle) {
                Ok(Some(game)) => game,
                Ok(None) => return,
                Err(error) => {
                    report.say(format!("no launcher: {error}"));
                    return;
                }
            }
        };
        let mut lines = Vec::new();
        let began = now();
        let loaded = front::Front::load(
            &game.path,
            MENU_SUPPORT,
            game.title,
            crate::settings::Settings::kept(),
            &mut lines,
        );
        for line in lines {
            report.say(line);
        }
        match loaded {
            Ok(front) => break (front, game.path, began),
            Err(error) => {
                report.say(format!("no menu for {}: {error}", game.name()));
                report.save();
                if games.len() == 1 || failed.contains(&game.path) {
                    return;
                }
                failed.push(game.path);
            }
        }
    };
    let after = free();
    let loaded = format!(
        "menu loaded in {} ms; pages {} B; free: largest {} total {} B",
        now().wrapping_sub(began) / 1000,
        front.bytes(),
        after.0,
        after.1
    );
    report.say(loaded.clone());
    report.save();
    saver::begin(&source, front.title());
    match music::open(&source) {
        Ok(line) => report.say(line),
        Err(why) => report.say(format!("no music: {why}")),
    }
    report.say(format!(
        "free with the music opened: largest {} total {} B",
        free().0,
        free().1
    ));
    report.save();
    // Where the player is: the steps are shared with the other port.
    let mut flow = Flow::default();
    let mut asked = script::races().into_iter();
    let mut unattended = asked.len() > 0;
    let dealer = Dealer {
        fixed: script::fixed_luck(),
    };
    // The menu film's place, kept across races.
    let mut film = None;
    loop {
        // What the last race cut its small buffers from and no longer holds.
        crate::oag_trim_heap();
        // A test run's races fly themselves one after the other, then the menu stays.
        let track = asked.next();
        if unattended && track.is_none() {
            unattended = false;
            script::done(report);
        }
        let next = track.map(|track| {
            idle = u32::MAX;
            let track = format!(r"Data\Environments\{track}\track.vex");
            (
                Choice {
                    track,
                    mode: script::mode(),
                    ..Choice::default()
                },
                Power::Performance,
            )
        });
        front.set_records(crate::records::stored(report));
        music::enter_menu(front.options().audio.music_volume);
        let dealt = |(mut choice, power)| {
            dealer.start(&mut choice, clock());
            (choice, power)
        };
        let picked = next.or_else(|| {
            show(report, &mut front, &mut idle, (&source, &loaded, &mut film)).map(dealt)
        });
        let Some((mut choice, power)) = picked else {
            music::stop();
            return;
        };
        choice.hud_style = front.options().display.hud_style;
        // The campaign's screens may have just been let go.
        crate::oag_trim_heap();
        flow.press(Press::Start);
        if let Err(error) = run(
            report,
            &mut flow,
            &mut front,
            &source,
            &choice,
            (power, dealer),
        ) {
            flow.failed();
            report.say(format!("race not started: {error}"));
            report.save();
            front.say(error);
        } else {
            // The race may end by its own clock, with no press.
            flow.leave();
            // Before the menu is built again: its small pieces would settle in the race's empty
            // chunks and keep them from the next race (`ports/psp/README.md`, "Memory").
            crate::oag_trim_heap();
            front.home(&choice.class);
        }
        for step in flow.take_log() {
            report.say(format!("flow {step:?}"));
        }
        report.say(music::figures());
        report.save();
    }
}

/// Draws the menu until START is taken, or nothing was pressed for `idle` frames.
fn show(
    report: &mut Report,
    front: &mut front::Front,
    idle: &mut u32,
    (source, loaded, kept): (&str, &str, &mut Option<Player>),
) -> Option<(Choice, Power)> {
    let mut screen = gu::Gpu::new();
    screen.vsync = true;
    // The chip draws one picture while the next is laid out, unless `quick.txt` asks otherwise.
    screen.deferred = !has_word("onelist");
    screen.flush();
    // A race got back what the film took.
    let mut film = front.film_at().and_then(|at| {
        let before = free().1;
        let film = film::Film::start(source, at, kept.take())
            .map_err(|why| no_film(report, &why))
            .ok();
        if film.is_some() {
            report.say(format!(
                "film started: {before} B free before it, {} B with it",
                free().1
            ));
        }
        film
    });
    let (mut input, mut nav) = (Input::default(), MenuNav::default());
    let mut held = pad().buttons;
    let mut frame = 0_u32;
    let began = now();
    // Presses made before the page was up were not made at it.
    tapped();
    let picked = loop {
        let mut data = pad();
        // A press made while a page loaded, and let go again, is one all the same.
        data.buttons |= tapped();
        if data.buttons.bits() != held.bits() {
            *idle = u32::MAX;
        }
        held = data.buttons;
        let menu = recorded(&data).for_menu(front.triangle_leaves());
        nav.feed(TICK_SECONDS, menu.held, &mut input);
        if power::leaving() {
            front.flush();
            loop {
                // SAFETY: HOME's thread ends the program from here on.
                unsafe { psp::sys::sceKernelSleepThread() };
            }
        }
        let picked = front.update(&mut input);
        for line in front.take_lines() {
            report.say(line);
        }
        for line in saver::frame() {
            report.say(line);
        }
        if let Some(picked) = picked {
            break Some(picked);
        }
        if *idle == 0 {
            break None;
        }
        *idle = idle.saturating_sub(1);
        frame = frame.wrapping_add(1);
        music::log(frame);
        // A VOLUME row changed on a page is heard while the page is up.
        if frame.is_multiple_of(30) {
            music::play_menu(front.options().audio.music_volume);
        }
        present(&mut screen, front, &mut film, report);
        if frame == MEASURED {
            let rate = say_rate(report, now().wrapping_sub(began));
            // One visit's figures, read off the card after a start from it.
            if front.film_at().is_some() {
                let figures = film.as_ref().map(film::Film::figures).unwrap_or_default();
                film_report(&[loaded.into(), rate, figures, music::figures()]);
            }
        }
        if front.opening() {
            // The load that follows draws nothing, so this picture must be up first.
            screen.drain();
        }
    };
    if let Some(film) = film.take() {
        let line = film.stop(kept);
        crate::oag_trim_heap();
        report.say(line.clone());
        film_report(&[line, music::figures()]);
        report.say(format!("film stopped: {} B free without it", free().1));
    }
    front.set_film(false);
    front.drop_craft(&mut screen);
    // The GE is done with the menu's pages before they are let go.
    screen.reset_buffers();
    picked
}

/// The pictures of a menu visit that are timed: ten seconds at the screen's rate.
const MEASURED: u32 = 600;

fn say_rate(report: &mut Report, microseconds: u32) -> String {
    let tenths = u64::from(MEASURED) * 10_000_000 / u64::from(microseconds.max(1));
    let line = format!(
        "menu: {MEASURED} pictures in {} ms, {}.{} a second",
        microseconds / 1000,
        tenths / 10,
        tenths % 10
    );
    report.say(line.clone());
    report.save();
    line
}

/// The one line a player gets where the menu keeps the still.
fn no_film(report: &mut Report, why: &str) {
    let line = format!("no menu film: {why}");
    report.say(line.clone());
    film_report(&[line]);
}

/// The film's figures, in `result-menu.txt`.
fn film_report(lines: &[String]) {
    let mut report = Report::appending(c"result-menu.txt");
    for line in lines {
        report.say(line.clone());
    }
    report.save();
}

/// The buttons pressed since this was last asked, held or not.
fn tapped() -> CtrlButtons {
    let mut latch = SceCtrlLatch::default();
    // SAFETY: one record is given.
    unsafe { psp::sys::sceCtrlReadLatch(&mut latch) };
    CtrlButtons::from_bits_truncate(latch.ui_make)
}

// Inlined into its one caller it puts a branch of the program out of a MIPS jump's reach.
#[inline(never)]
fn present(
    screen: &mut gu::Gpu,
    front: &mut front::Front,
    film: &mut Option<film::Film>,
    report: &mut Report,
) {
    front.load_cards(screen);
    front.load_craft(screen);
    let playing = film.as_mut().map(film::Film::tick);
    if let Some(Err(why)) = &playing {
        no_film(report, why);
    }
    front.set_film(matches!(playing, Some(Ok(true))));
    screen.begin_frame(0xff00_0000, Mat4::IDENTITY, Mat4::IDENTITY);
    front.draw();
    front.draw_craft(screen);
    front.paint_notice();
    if screen.deferred {
        screen.submit_paced(1);
    } else {
        screen.end_frame();
        screen.show(true);
    }
    if let Some(film) = film {
        film.submitted();
    }
}

/// The largest free block a race started again needs to keep its pictures: a circuit's file,
/// up to 6.5 MB, is read into one, and what is made of it stands beside it for a while.
const RESTART_ROOM: usize = 8 * 1024 * 1024;

/// The races of `choice` from the ISO: one, and the next circuit's for every NEXT RACE, until
/// the person leaves.
fn run(
    report: &mut Report,
    flow: &mut Flow,
    front: &mut front::Front,
    source: &str,
    choice: &Choice,
    (power, dealer): (Power, Dealer),
) -> Result<(), String> {
    let mut choice = choice.clone();
    while let Some(next) = one_race(report, flow, front, source, &choice, (power, dealer))? {
        report.say(format!("next race: {}", next.track));
        report.save();
        choice = next;
        // As between races from the menu: what the last one cut and no longer holds.
        crate::oag_trim_heap();
    }
    // A press that left the race is not one on the menu.
    while pad()
        .buttons
        .intersects(CtrlButtons::CROSS | CtrlButtons::START)
    {
        crate::vblank();
    }
    Ok(())
}

/// One race of `choice`, run again while RACE AGAIN asks; the race NEXT RACE runs, where
/// that was taken. Everything the race loaded is let go on return.
#[inline(never)]
fn one_race(
    report: &mut Report,
    flow: &mut Flow,
    front: &mut front::Front,
    source: &str,
    choice: &Choice,
    (power, dealer): (Power, Dealer),
) -> Result<Option<Choice>, String> {
    let mut report_race = Report::appending(c"result-menu.txt");
    report_race.say(crate::NAME.into());
    report_race.say(format!(
        "{} {} {} {}",
        choice.mode.name(),
        choice.track,
        choice.team,
        choice.class
    ));
    report_race.save();
    // The race's own low mark starts later; this one is the load before it.
    crate::mark_free();
    show_loading(&mut report_race, front, choice, dealer);
    front.ready_pause(choice.mode.name());
    let mut picture = Picture::from_disc(&mut report_race, source, choice)?;
    front.read_pages(&mut |line| report_race.say(line));
    report_race.say(format!(
        "lowest free loading the race: {} B",
        crate::lowest_free()
    ));
    let after = free();
    report.say(format!(
        "race loaded from the ISO; free: largest {} total {} B",
        after.0, after.1
    ));
    report.save();
    let mut course = Course {
        choice: choice.clone(),
        source: source.into(),
        from_iso: true,
        label: "",
        power,
        options: front.options(),
    };
    let pausing = &mut Pausing::disc(flow, front);
    music::stop();
    say_luck(&mut report_race, &course.choice);
    while race(
        &mut report_race,
        &mut picture,
        !has_word("autopilot") && (script::races().is_empty() || script::Script::read().hold),
        &course,
        pausing,
    ) {
        // RESTART RACE and RACE AGAIN, on the rows as the pause left them.
        if let Some(options) = pausing.options() {
            course.options = options;
        }
        dealer.again(&mut course.choice, clock());
        say_luck(&mut report_race, &course.choice);
        // The new race loads beside the pictures the last one drew.
        crate::oag_trim_heap();
        let largest = free().0;
        if largest < RESTART_ROOM {
            report_race.say(format!("the pictures load again: {largest} B in one block"));
            drop(picture);
            crate::oag_trim_heap();
            if let Some(front) = pausing.menu() {
                show_loading(&mut report_race, front, &course.choice, dealer);
            }
            picture = Picture::from_disc(&mut report_race, source, &course.choice)?;
        }
    }
    music::hold();
    if !pausing.take_next() {
        return Ok(None);
    }
    if let Some(mut leg) = pausing.take_leg() {
        dealer.again(&mut leg, clock());
        return Ok(Some(leg));
    }
    Ok(pausing
        .next_circuit(&choice.track, choice.mode)
        .map(|track| {
            let mut next = choice.clone();
            next.track = track;
            dealer.start(&mut next, clock());
            next
        }))
}

/// The screen of the load that follows. A test run's tip is the desktop's draw 3, so the two
/// pictures compare; a person's comes off the clock.
#[inline(never)]
fn show_loading(report: &mut Report, front: &mut front::Front, choice: &Choice, dealer: Dealer) {
    let seed = if dealer.fixed { 3 } else { clock() };
    let began = now();
    let shown = front.show_loading(choice, seed);
    match shown {
        Ok(()) => report.say(format!(
            "loading screen painted in {} ms",
            now().wrapping_sub(began) / 1000
        )),
        Err(why) => {
            report.say(format!("no loading screen: {why}"));
            front.show_loading_word();
        }
    }
    report.save();
}

/// The system timer: what a race's seed is drawn from.
pub(crate) fn clock() -> u64 {
    // SAFETY: reads the system timer.
    unsafe { psp::sys::sceKernelGetSystemTimeWide() as u64 }
}

/// The seeds of the race about to start, so a race a player reports can be flown again.
fn say_luck(report: &mut Report, choice: &Choice) {
    report.say(format!("seed {} roster {}", choice.seed, choice.roster()));
    report.save();
}

/// The circuit's file a race of `choice` flies: a Zone race's is the title's Zone environment,
/// as the race's own load picks it (`oag_raceplay`'s track inputs).
fn circuit_of(choice: &Choice, title: &oag_title::Title) -> String {
    let zone = choice.mode == oag_race::Mode::Zone
        || (choice.mode == oag_race::Mode::Detonator
            && title.race.detonator.is_some_and(|d| d.races_zone_circuit));
    if zone {
        title.race.zone.variant_of(&choice.track)
    } else {
        choice.track.clone()
    }
}

impl Picture {
    /// The pictures of a race of `choice`, all from the ISO at `source`.
    fn from_disc(report: &mut Report, source: &str, choice: &Choice) -> Result<Self, String> {
        let started = crate::now();
        let loaded = n3ds_drive::field::Field::load(source, choice)?;
        let loaded_ms = crate::now().wrapping_sub(started) / 1000;
        let title = loaded.title;
        let teams = loaded.teams.clone();
        let flown = loaded.slot_hulls.clone();
        // A run without weapons races a field that was not loaded with them.
        let spare = (!has_word("noweapons")).then_some(loaded);
        let mut crafts: Vec<(String, SlotWorn)> = Vec::new();
        let slots = teams
            .iter()
            .zip(flown)
            .map(|craft| {
                let craft = (craft.0.clone(), craft.1);
                crafts
                    .iter()
                    .position(|held| *held == craft)
                    .unwrap_or_else(|| {
                        crafts.push(craft);
                        crafts.len() - 1
                    })
            })
            .collect();
        let (disc, gantry, cards) =
            crate::gantry::circuit(source, &circuit_of(choice, title), |line| report.say(line))?;
        let circuit_ms = crate::now().wrapping_sub(started) / 1000 - loaded_ms;
        let weapons = weapons::Models::disc(source, title, |line| report.say(line));
        let (disc_hulls, disc_wrecks, disc_plumes) =
            hulls_of(source, choice.mode, &crafts, |line| report.say(line))?;
        report.say(format!(
            "load ms: race {loaded_ms}, circuit {circuit_ms}, hulls and weapons {}",
            crate::now().wrapping_sub(started) / 1000 - loaded_ms - circuit_ms
        ));
        Ok(Self {
            circuit: None,
            files: Vec::new(),
            weapon_files: Vec::new(),
            // No packed path: a race from the ISO culls by the disc's own sets.
            sight: n3ds_drive::sight::Sight::new(&[]),
            hulls: Vec::<scene::Scene>::new(),
            far_hulls: Vec::new(),
            disc_hulls,
            disc_wrecks,
            disc_plumes,
            teams: crafts.into_iter().map(|(team, _)| team).collect(),
            slots,
            disc,
            gantry,
            cards,
            sky: None,
            weapons,
            shadow_shape: Default::default(),
            moved_at: None,
            pad_colours: Vec::new(),
            loaded: spare,
            sound: None,
        })
    }
}
