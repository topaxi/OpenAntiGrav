//! The lower screen's map on the discs' own circuits.

use n3ds_drive::disc_offer;
use n3ds_drive::field::Field;
use n3ds_drive::menu::choice;
use n3ds_drive::minimap::{HEIGHT, Minimap, Style, WIDTH};
use n3ds_drive::{pure_results, shell};
use oag_gameplay::InputSnapshot;
use oag_raceplay::front::Offer;

/// The look of the game on the disc at `path`.
fn style(path: &str, image: &str) -> Style {
    let title: &'static oag_title::Title = match image {
        "pulse-psp-eu.chd" => oag_pulse::TITLE,
        _ => oag_pure::TITLE,
    };
    let support = include_str!("../menu-support.txt");
    let shell = shell::load(path, support, title, None, &mut Vec::new()).expect("the menu");
    let read = |pages: &pure_results::Source| pages.read(path, title, &shell.strings);
    let pages = (shell.pure_pages.as_ref()).map(|pages| read(pages).expect("the pages"));
    Style::of(Some(&shell), pages.as_ref())
}

/// The picture, row by row, RGB.
fn picture(map: &mut Minimap) -> Vec<u8> {
    let mut rgb = vec![0; WIDTH * HEIGHT * 3];
    map.renew();
    map.take(|x, column| {
        for (up, &pixel) in column.iter().enumerate() {
            let at = ((HEIGHT - 1 - up) * WIDTH + x) * 3;
            rgb[at] = (pixel >> 11) as u8 * 8;
            rgb[at + 1] = (pixel >> 5 & 63) as u8 * 4;
            rgb[at + 2] = (pixel & 31) as u8 * 8;
        }
    });
    rgb
}

fn raced(image: &str, circuit: &str) -> (Field, Minimap) {
    let path = oag_testdata::image(image).expect("the image");
    let path = path.to_str().expect("a path");
    let style = style(path, image);
    let offer = Offer::parse(&disc_offer::choices(path, None).expect("choices")).expect("offer");
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().into();
    let item = offer.circuits.race.iter().find(|item| item.id == circuit);
    let item = item.unwrap_or_else(|| panic!("{circuit} in {:?}", offer.circuits.race));
    pick.circuit.clone_from(&item.id);
    let mut field = Field::load(path, &choice(&pick, &offer)).expect("the race");
    field.race.core.sim.set_autopilot(true);
    let map = Minimap::new(&field, &item.label, style).expect("a map");
    (field, map)
}

/// Writes the picture into the folder `OAG_MAP_OUT` names, for the eye.
fn keep(circuit: &str, shown: Vec<u8>) {
    if let Some(folder) = std::env::var_os("OAG_MAP_OUT") {
        let mut file = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
        file.extend(shown);
        let path = std::path::Path::new(&folder).join(format!("{circuit}.ppm"));
        std::fs::write(path, file).expect("written");
    }
}

/// Red if a craft of a race is drawn off the circuit's line, if one before the own craft is
/// told as behind it or a lap away, or if a picture in which nothing moved is sent to the
/// screen again.
fn every_craft_is_on_the_line(image: &str, circuit: &str) {
    let (mut field, mut map) = raced(image, circuit);
    let line = picture(&mut map);
    let track =
        |x: usize, y: usize| line[(y * WIDTH + x) * 3 + 2] > 200 && line[(y * WIDTH + x) * 3] < 160;
    for tick in 0..2400 {
        field.tick(InputSnapshot::default());
        map.follow(&field);
        for (note, ahead) in map.notes() {
            let Ok(seconds) = note.parse::<f32>() else {
                continue;
            };
            assert!(
                seconds.abs() < 60.0 && (seconds == 0.0 || (seconds < 0.0) == ahead),
                "{circuit}: {note} for a craft that is ahead: {ahead}, tick {tick}"
            );
        }
        if tick % 240 != 239 {
            continue;
        }
        for [x, y] in map.spots() {
            let (x, y) = (*x as usize, *y as usize);
            let near = (x.saturating_sub(5)..x + 6)
                .any(|x| (y.saturating_sub(5)..y + 6).any(|y| track(x, y)));
            assert!(
                near,
                "{circuit}: a craft at {x} {y} off the line, tick {tick}"
            );
        }
    }
    // A call draws one row at most.
    for _ in 0..field.race.core.sim.world.ship_count {
        map.follow(&field);
    }
    let shown = picture(&mut map);
    map.follow(&field);
    let mut again = 0;
    map.take(|_, _| again += 1);
    assert_eq!(again, 0, "nothing moved, and columns were sent");
    keep(circuit, shown);
}

#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn talons_junction_with_its_loop() {
    every_craft_is_on_the_line("pulse-psp-eu.chd", "16_Track");
}

#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_circuit_with_a_fork() {
    every_craft_is_on_the_line("pulse-psp-eu.chd", "07_Track");
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn sol_2() {
    every_craft_is_on_the_line("pure-psp-eu.chd", "Sol 2");
}

/// Every circuit of both discs has a map whose line stays within its room.
#[test]
#[ignore = "needs the Pulse and Pure PSP disc images"]
fn every_circuit_fits() {
    for image in ["pulse-psp-eu.chd", "pure-psp-eu.chd"] {
        let path = oag_testdata::image(image).expect("the image");
        let list = disc_offer::choices(path.to_str().expect("a path"), None).expect("choices");
        for item in Offer::parse(&list).expect("offer").circuits.race {
            let (_, mut map) = raced(image, &item.id);
            let shown = picture(&mut map);
            // Both games' `TrackColor` as the screen has it.
            let lit = |x: usize, y: usize| shown[(y * WIDTH + x) * 3..][..3] == [152, 216, 224];
            let line = (32..200).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
            let out = line.filter(|&(x, y)| lit(x, y) && !(10..190).contains(&x));
            assert_eq!(out.count(), 0, "{}: outside its room", item.label);
            assert!(
                (32..200).any(|y| (10..190).any(|x| lit(x, y))),
                "{}: no line",
                item.label
            );
            keep(&item.id, shown);
        }
    }
}
