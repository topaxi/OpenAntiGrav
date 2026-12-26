//! Runs the PSP's race on the desktop and says how long a PSP's processor may take for it.
//! `../README.md` says what is measured and what is a guess.

mod cache;
mod costs;
mod decode;
mod lists;
mod machine;
mod memory;
mod profile;
mod program;
mod search;
mod system;
mod threads;

use costs::Costs;
use machine::{Machine, Wanted};
use memory::Memory;
use profile::Trace;
use program::Program;
use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use system::System;

const USAGE: &str = "\
psp-model <EBOOT.PBP> <folder> <out> [name=value ...]

Runs the program with <folder> as its memory stick and writes <out>.lists, .functions, .calls,
.misses (cache misses by instruction, and whether the data was the program's, a stack's or heap)
and whatever the program itself writes, as <out>.<its name>.

  costs=FILE         other costs than costs.txt; any one of them can also be given by name
  from=N             the first race step that is counted (1)
  leave=N            the race step at which the race is left by its menu (never)
  placement=N        functions elsewhere in the instruction cache, N a random seed (0: as linked)
  pad=ADDRESS        16 KB from this hexadecimal address on cost nothing, as in the scratchpad
  tick=NAME          the end of the name of the function that is a race step
  trace=N,N,...      race steps to search a placement for, which goes to <out>.places
  passes=N           how often the search goes through all functions (6)";

struct Options {
    costs: Costs,
    wanted: Wanted,
    leave: u64,
    trace: Vec<u64>,
    passes: usize,
}

impl Options {
    fn read(words: &[String]) -> Result<Self, Box<dyn Error>> {
        let pairs = words
            .iter()
            .map(|w| w.split_once('=').ok_or(format!("no `=`: {w}")))
            .collect::<Result<Vec<_>, _>>()?;
        let costs = match pairs.iter().find(|p| p.0 == "costs") {
            Some((_, file)) => Costs::read(&std::fs::read_to_string(file)?)?,
            None => Costs::read(include_str!("../costs.txt"))?,
        };
        let mut options = Self {
            costs,
            wanted: Wanted {
                tick: "oag_raceplay::Race>::tick_body".into(),
                from: 1,
                placement: 0,
                in_pad: 0..0,
            },
            leave: u64::MAX,
            trace: Vec::new(),
            passes: 6,
        };
        for (name, value) in pairs {
            match name {
                "costs" => {}
                "from" => options.wanted.from = value.parse()?,
                "leave" => options.leave = value.parse()?,
                "placement" => options.wanted.placement = value.parse()?,
                "pad" => {
                    let start = u32::from_str_radix(value, 16)?;
                    options.wanted.in_pad = start..start + 0x4000;
                }
                "tick" => options.wanted.tick = value.into(),
                "trace" => {
                    options.trace = value.split(',').map(str::parse).collect::<Result<_, _>>()?
                }
                "passes" => options.passes = value.parse()?,
                _ => {
                    if !options.costs.set(name, value.parse()?) {
                        return Err(format!("unknown: {name}").into());
                    }
                }
            }
        }
        Ok(options)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [eboot, folder, out, rest @ ..] = &words[..] else {
        return Err(USAGE.into());
    };
    let options = Options::read(rest)?;
    let mut memory = Memory::new();
    let program = Program::load(&std::fs::read(eboot)?, &mut memory);
    let mut system = System::new(Path::new(folder).into(), out, options.leave, program.end)?;
    let trace = Trace::new(options.trace);
    let mut machine = Machine::new(&options.costs, &program, memory, &options.wanted, trace)?;
    let began = std::time::Instant::now();
    machine.run(&mut system);
    let ms = |cycles: f64| cycles / options.costs.clock / 1000.0;
    eprintln!(
        "{} race steps, {} instructions, {:.0} ms of a PSP, {:.0} of them idle; {:.0} s here",
        machine.ticks,
        machine.instructions,
        ms(machine.cycles),
        ms(machine.idle),
        began.elapsed().as_secs_f64(),
    );
    let file = |kind: &str| File::create(format!("{out}.{kind}")).map(BufWriter::new);
    machine
        .profile
        .write_functions(&program, file("functions")?)?;
    machine.profile.write_misses(file("misses")?)?;
    machine.profile.write_calls(&program, file("calls")?)?;
    if !machine.trace.pictures.is_empty() {
        let pictures = &machine.trace.pictures;
        let places = search::places(pictures, &program.functions, options.passes);
        std::fs::write(format!("{out}.places"), places)?;
    }
    Ok(())
}
