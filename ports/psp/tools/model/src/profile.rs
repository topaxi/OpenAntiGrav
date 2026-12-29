//! Where the time goes: by function, by caller, and the runs of instructions of chosen pictures.

use crate::memory::BASE;
use crate::program::{Function, Program};
use crate::search::Run;
use std::collections::HashMap;
use std::io::{self, Write};

#[derive(Default, Clone, Copy)]
pub struct Counts {
    pub instructions: u64,
    pub instruction_misses: u64,
    pub data_misses: u64,
    pub cycles: f64,
    /// Cycles spent waiting for a float.
    pub float_wait: f64,
    calls: u64,
    /// With everything it called.
    inclusive: f64,
    depth: u32,
}

/// The parts of a race step, as `oag_physics::tick_span::Part` orders them.
const PARTS: [&str; 5] = ["rest", "physics", "AI", "collision", "particles"];

/// What a function cost inside one part of the race step.
#[derive(Default, Clone, Copy)]
struct Share {
    cycles: f64,
    instruction_misses: u64,
    data_misses: u64,
}

/// The race steps the program itself times, split as it splits them.
#[derive(Default)]
struct Steps {
    /// Whether one runs, and the part it is in.
    now: Option<usize>,
    count: u64,
    functions: HashMap<usize, [Share; PARTS.len()]>,
    /// The cycles of each part so far.
    spent: [f64; PARTS.len()],
    /// In `rest`, with everything it called that is `rest` too.
    inclusive: HashMap<usize, f64>,
    edges: HashMap<(usize, usize), (u64, f64)>,
}

/// Where the data of a miss lies.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Holds {
    Program,
    Stack,
    Heap,
}

/// The calls a thread is in.
#[derive(Default)]
pub struct Stack(Vec<Call>);

struct Call {
    returns_to: u32,
    function: usize,
    caller: usize,
    since: f64,
    /// The step clock's `rest` then.
    rest: f64,
}

pub struct Profile {
    /// Whether what happens now is counted.
    pub on: bool,
    pub functions: Vec<Counts>,
    pub stack: Stack,
    edges: HashMap<(usize, usize), (u64, f64)>,
    system: HashMap<(usize, usize), u64>,
    /// How often a copy of so many bytes was made, by where it returns to.
    copies: HashMap<(u32, u32), u64>,
    /// Misses by instruction: of itself, or of the data it wanted.
    misses: HashMap<(u32, Option<Holds>), u64>,
    steps: Steps,
}

impl Profile {
    pub fn new(functions: usize) -> Self {
        Self {
            on: false,
            functions: vec![Counts::default(); functions],
            stack: Stack::default(),
            edges: HashMap::new(),
            system: HashMap::new(),
            copies: HashMap::new(),
            misses: HashMap::new(),
            steps: Steps::default(),
        }
    }

    pub fn call(&mut self, function: usize, caller: usize, returns_to: u32, now: f64) {
        if self.on {
            self.functions[function].calls += 1;
            self.functions[function].depth += 1;
            self.stack.0.push(Call {
                returns_to,
                function,
                caller,
                since: now,
                rest: self.steps.spent[0],
            });
        }
    }

    pub fn returned(&mut self, to: u32, now: f64) {
        if !self.on {
            return;
        }
        // A function that ended by jumping into another leaves its own call open above.
        while let Some(near) = self
            .stack
            .0
            .iter()
            .rev()
            .take(41)
            .position(|c| c.returns_to == to)
        {
            let call = self.stack.0.pop().unwrap();
            let time = now - call.since;
            let counts = &mut self.functions[call.function];
            counts.depth -= 1;
            let rest = self.steps.spent[0] - call.rest;
            if counts.depth == 0 {
                counts.inclusive += time;
                if rest > 0.0 {
                    *self.steps.inclusive.entry(call.function).or_default() += rest;
                }
            }
            if near == 0 {
                let edge = self.edges.entry((call.caller, call.function)).or_default();
                edge.0 += 1;
                edge.1 += time;
                if rest > 0.0 {
                    let edge = (self.steps.edges)
                        .entry((call.caller, call.function))
                        .or_default();
                    edge.0 += 1;
                    edge.1 += rest;
                }
                break;
            }
        }
    }

    pub fn is_in(&self, function: Option<usize>) -> bool {
        function.is_some_and(|f| self.functions[f].depth > 0)
    }

    /// The step the program times is in `part`, or none is.
    #[inline(always)]
    pub fn step_in(&mut self, part: Option<usize>) {
        self.steps.count += u64::from(self.steps.now.is_none() && part.is_some());
        self.steps.now = part;
    }

    #[inline(always)]
    pub fn step_spent(&mut self, function: usize, cycles: f64, missed: bool, data: u64) {
        if let Some(part) = self.steps.now {
            self.steps.spent[part] += cycles;
            let share = &mut self.steps.functions.entry(function).or_default()[part];
            share.cycles += cycles;
            share.instruction_misses += u64::from(missed);
            share.data_misses += data;
        }
    }

    /// The parts of a race step in cycles a step, then what `rest` is made of: by function,
    /// alone and with what it called, and by caller.
    pub fn write_steps(&self, program: &Program, mut out: impl Write) -> io::Result<()> {
        let steps = &self.steps;
        let count = steps.count.max(1) as f64;
        let name = |at: usize| program.functions[at].readable();
        writeln!(out, "{} timed steps; cycles a step", steps.count)?;
        for (part, (what, spent)) in PARTS.iter().zip(steps.spent).enumerate() {
            let of = steps.functions.values().map(|f| f[part]);
            let (code, data) = of.fold((0, 0), |sum, s| {
                (sum.0 + s.instruction_misses, sum.1 + s.data_misses)
            });
            writeln!(
                out,
                "{:9.0} cycles {:7.1} code misses {:7.1} data misses {what}",
                spent / count,
                code as f64 / count,
                data as f64 / count
            )?;
        }
        writeln!(out, "rest: self with-calls code-misses data-misses name")?;
        let mut order: Vec<_> = steps.functions.iter().map(|(f, s)| (*f, s[0])).collect();
        order.sort_by(|a, b| b.1.cycles.total_cmp(&a.1.cycles).then(a.0.cmp(&b.0)));
        for (function, share) in order {
            writeln!(
                out,
                "{:9.0} {:9.0} {:7.1} {:7.1} {}",
                share.cycles / count,
                steps.inclusive.get(&function).copied().unwrap_or(0.0) / count,
                share.instruction_misses as f64 / count,
                share.data_misses as f64 / count,
                name(function)
            )?;
        }
        writeln!(out, "rest: with-calls calls name <- caller")?;
        let mut edges: Vec<_> = steps.edges.iter().collect();
        edges.sort_by(|a, b| b.1.1.total_cmp(&a.1.1).then(a.0.cmp(b.0)));
        for ((caller, function), (calls, cycles)) in edges {
            writeln!(
                out,
                "{:9.0} {:8.2} {} <- {}",
                cycles / count,
                *calls as f64 / count,
                name(*function),
                name(*caller)
            )?;
        }
        Ok(())
    }

    pub fn copy(&mut self, returns_to: u32, bytes: u32) {
        if self.on {
            *self.copies.entry((returns_to, bytes)).or_default() += 1;
        }
    }

    pub fn missed(&mut self, instruction: u32, data: Option<Holds>) {
        *self.misses.entry((instruction, data)).or_default() += 1;
    }

    pub fn write_misses(&self, mut out: impl Write) -> io::Result<()> {
        let mut misses: Vec<_> = self.misses.iter().collect();
        misses.sort();
        writeln!(out, "address count what")?;
        for ((at, data), count) in misses {
            let what = data.map_or("Code".into(), |d| format!("{d:?}"));
            writeln!(out, "{:07x} {count} {what}", at - BASE)?;
        }
        Ok(())
    }

    pub fn system_call(&mut self, call: usize) {
        if self.on {
            // The stub itself is on top, the function that wanted it below.
            let caller = self.stack.0.iter().nth_back(1).map_or(0, |c| c.function);
            *self.system.entry((call, caller)).or_default() += 1;
        }
    }

    pub fn write_functions(&self, program: &Program, mut out: impl Write) -> io::Result<()> {
        let total: f64 = self.functions.iter().map(|c| c.cycles).sum();
        let mut order: Vec<_> = self.functions.iter().zip(&program.functions).collect();
        order.sort_by(|a, b| b.0.cycles.total_cmp(&a.0.cycles));
        writeln!(out, "{:.1} million cycles", total / 1e6)?;
        writeln!(
            out,
            "self% self-Mcyc incl-Mcyc Minstr kImiss kDmiss Mfloatwait calls name"
        )?;
        for (counts, function) in order.into_iter().take(400) {
            writeln!(
                out,
                "{:5.2} {:9.2} {:9.2} {:9.2} {:7.1} {:7.1} {:7.2} {:8} {}",
                counts.cycles / total * 100.0,
                counts.cycles / 1e6,
                counts.inclusive / 1e6,
                counts.instructions as f64 / 1e6,
                counts.instruction_misses as f64 / 1e3,
                counts.data_misses as f64 / 1e3,
                counts.float_wait / 1e6,
                counts.calls,
                function.readable(),
            )?;
        }
        Ok(())
    }

    pub fn write_calls(&self, program: &Program, mut out: impl Write) -> io::Result<()> {
        let name = |at: usize| program.functions[at].readable();
        let mut edges: Vec<_> = self.edges.iter().collect();
        edges.sort_by(|a, b| b.1.1.total_cmp(&a.1.1).then(a.0.cmp(b.0)));
        writeln!(out, "Mcyc calls name <- caller")?;
        for ((caller, function), (count, cycles)) in edges.into_iter().take(1500) {
            let (function, caller) = (name(*function), name(*caller));
            writeln!(out, "{:9.3} {count:8} {function} <- {caller}", cycles / 1e6)?;
        }
        let mut system: Vec<_> = self.system.iter().collect();
        system.sort_by_key(|(at, count)| (std::cmp::Reverse(**count), **at));
        for ((call, caller), count) in system {
            let (call, caller) = (&program.calls[*call], name(*caller));
            writeln!(out, "system {count:8} {call} <- {caller}")?;
        }
        let mut copies: Vec<_> = self.copies.iter().collect();
        copies.sort_by_key(|((at, bytes), count)| {
            (std::cmp::Reverse(u64::from(*bytes) * **count), *at)
        });
        for ((at, bytes), count) in copies.into_iter().take(300) {
            let at = at - BASE;
            let owner = program.functions.partition_point(|f| f.start <= at) - 1;
            writeln!(
                out,
                "copy {count:8} of {bytes:6} B to {at:07x} {}",
                name(owner)
            )?;
        }
        Ok(())
    }
}

/// The runs of instructions of the wanted pictures.
pub struct Trace {
    wanted: Vec<u64>,
    now: bool,
    first: u32,
    last: u32,
    function: Option<usize>,
    pub pictures: Vec<Vec<Run>>,
}

impl Trace {
    pub fn new(wanted: Vec<u64>) -> Self {
        Self {
            wanted,
            now: false,
            first: 0,
            last: 0,
            function: None,
            pictures: Vec::new(),
        }
    }

    #[inline(always)]
    pub fn step(&mut self, address: u32, function: usize) {
        if !self.now {
            return;
        }
        if self.last.wrapping_add(4) != address || self.function != Some(function) {
            self.end_run();
            self.first = address;
            self.function = Some(function);
        }
        self.last = address;
    }

    fn end_run(&mut self) {
        if self.function.is_some() {
            let run = Run(self.first - BASE, self.last - BASE);
            self.pictures.last_mut().unwrap().push(run);
        }
    }

    /// The race step `number` begins.
    pub fn tick(&mut self, number: u64) {
        if self.now {
            self.end_run();
        }
        self.function = None;
        self.now = self.wanted.contains(&number);
        if self.now {
            self.pictures.push(Vec::new());
        }
    }
}

/// The number of the function each instruction belongs to.
pub fn owners(functions: &[Function], instructions: usize) -> Vec<u32> {
    let mut at = 0;
    (0..instructions as u32)
        .map(|i| {
            while functions.get(at + 1).is_some_and(|f| f.start <= i * 4) {
                at += 1;
            }
            at as u32
        })
        .collect()
}
