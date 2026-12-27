//! A block of figures for every race that reaches its finish, added to `races.txt` on the
//! card, so that an earlier race's figures stay.

use std::io::Write as _;

use crate::session::Session;
use crate::{VERSION, machine, meter, sound};

const FILE: &str = "sdmc:/oag-n3ds/races.txt";
/// The most pictures a race's figures hold: eleven minutes at 60 a second.
const MOST: usize = 40_000;

/// The pictures of the race being driven.
#[derive(Default)]
pub struct Races {
    whole: Vec<f32>,
    cpu: Vec<f32>,
    gpu: Vec<f32>,
    late: u32,
    tick: u64,
    written: bool,
}

impl Races {
    /// Takes the picture just shown, and writes the race's block at its finish. `racing` is
    /// whether the race was what the picture showed, not a menu or a pause.
    pub fn frame(
        &mut self,
        session: &Session,
        frame: &meter::Frame,
        racing: bool,
        audio: &sound::Audio,
    ) -> Option<Vec<String>> {
        let tick = session.field.race.core.sim.world.tick;
        // A clock that went back is another race.
        if tick < self.tick {
            *self = Self::default();
        }
        self.tick = tick;
        if !racing || self.written {
            return None;
        }
        if self.whole.len() < MOST {
            self.whole.push(frame.whole);
            self.cpu.push(frame.cpu);
            self.gpu.push(frame.gpu);
            self.late += u32::from(frame.late);
        }
        if session.field.race.core.results().is_some() {
            self.written = true;
            return Some(self.write(session, audio));
        }
        None
    }

    fn write(&mut self, session: &Session, audio: &sound::Audio) -> Vec<String> {
        let pick = &session.flown;
        let slot = session.field.race.core.player_slot();
        let world = &session.field.race.core.sim.world;
        let laps: Vec<String> = world.race[slot]
            .lap_splits
            .iter()
            .flatten()
            .map(u32::to_string)
            .collect();
        let pictures = self.whole.len();
        let [mean, p95, worst] = meter::spread(&mut self.whole);
        let cpu = meter::spread(&mut self.cpu);
        let gpu = meter::spread(&mut self.gpu);
        let mut block = vec![
            format!("== race {VERSION}"),
            format!(
                "{} {} {} {} weapons {} difficulty {} driver {}",
                session.choice.mode.name(),
                pick.circuit,
                pick.team,
                pick.class,
                pick.weapons,
                pick.difficulty,
                pick.driver
            ),
            format!(
                "load {:.0} ms, speed plans {:.0} ms",
                session.took.0, session.took.1
            ),
            format!(
                "finished at tick {}, place {}/{}, lap ticks {}",
                world.tick,
                session.field.race.core.places()[slot],
                world.ship_count,
                laps.join(" ")
            ),
            format!(
                "{pictures} pictures, ms mean/95%/worst {mean:.1}/{p95:.1}/{worst:.1}, CPU {:.1}/{:.1}, GPU {:.1}/{:.1}, late {}",
                cpu[0], cpu[2], gpu[0], gpu[2], self.late
            ),
        ];
        block.extend(audio.figures());
        block.extend(machine::memory());
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(FILE);
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{}", block.join("\n"));
        }
        block
    }
}
