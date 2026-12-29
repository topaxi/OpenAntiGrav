//! Looks for a set of the instruction cache for each hot function, so that functions which run
//! after one another do not push each other out.

use crate::cache::{LINE, SETS};
use crate::program::Function;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The most times the search goes through all functions.
const PASSES: usize = 6;

/// Instructions that ran one after another within a function, first and last address.
#[derive(Clone, Copy)]
pub struct Run(pub u32, pub u32);

/// A function's number and one of its lines.
type Step = (u16, u16);

/// The lines the functions run through, when each starts at the beginning of a line.
struct Steps {
    steps: Vec<Step>,
    /// The function of each number.
    hot: Vec<usize>,
}

impl Steps {
    fn new(runs: &[Run], functions: &[Function]) -> Self {
        let mut number = vec![None; functions.len()];
        let (mut steps, mut hot) = (Vec::new(), Vec::new());
        for &Run(first, last) in runs {
            let at = functions.partition_point(|f| f.start <= first) - 1;
            // Behind the last function stand the system calls' stubs.
            if at + 1 >= functions.len() {
                continue;
            }
            let number = *number[at].get_or_insert_with(|| {
                hot.push(at);
                (hot.len() - 1) as u16
            });
            let start = functions[at].start;
            for line in (first - start) / LINE..=(last - start) / LINE {
                let step = (number, line as u16);
                if steps.last() != Some(&step) {
                    steps.push(step);
                }
            }
        }
        Self { steps, hot }
    }
}

/// When a line ran, and which of all lines it is.
type Event = (u32, u32);

fn count(lines: impl Iterator<Item = (usize, u32)>) -> u32 {
    let mut cache = [[u32::MAX; 2]; SETS];
    lines.map(|(set, line)| missed(&mut cache[set], line)).sum()
}

/// 1 if `line` is in neither place of its set.
#[inline(always)]
fn missed([new, old]: &mut [u32; 2], line: u32) -> u32 {
    if *new == line {
        return 0;
    }
    let missed = u32::from(*old != line);
    *old = *new;
    *new = line;
    missed
}

/// Misses of one set in which the lines of `a` and `b` run, each in order of time.
fn together(a: &[Event], b: &[Event]) -> u32 {
    let mut set = [u32::MAX; 2];
    let (mut at, mut sum) = (0, 0);
    for &(time, line) in b {
        while let Some(&(_, other)) = a.get(at).filter(|e| e.0 < time) {
            sum += missed(&mut set, other);
            at += 1;
        }
        sum += missed(&mut set, line);
    }
    sum + a[at..].iter().map(|e| missed(&mut set, e.1)).sum::<u32>()
}

/// What runs in each set of the cache. A function moved from one set to another changes the
/// misses of those sets alone that its lines leave and come to.
struct Sets {
    /// By function and by the line's place after the function's first set.
    lines: Vec<Vec<(usize, Vec<Event>)>>,
    sets: Vec<Vec<Event>>,
    /// The misses of each set.
    missed: Vec<u32>,
}

impl Sets {
    fn new(steps: &[Step], count: usize) -> Self {
        let mut lines: Vec<BTreeMap<usize, Vec<Event>>> = vec![BTreeMap::new(); count];
        for (time, &(function, line)) in steps.iter().enumerate() {
            lines[usize::from(function)]
                .entry(usize::from(line) % SETS)
                .or_default()
                .push((time as u32, u32::from(function) << 16 | u32::from(line)));
        }
        Self {
            lines: lines.into_iter().map(|l| l.into_iter().collect()).collect(),
            sets: vec![Vec::new(); SETS],
            missed: vec![0; SETS],
        }
    }

    fn all(&self) -> u32 {
        self.missed.iter().sum()
    }

    fn put(&mut self, function: usize, first: u16) {
        for (after, events) in &self.lines[function] {
            let set = (usize::from(first) + after) % SETS;
            self.sets[set].extend(events);
            self.sets[set].sort_unstable();
            self.missed[set] = together(&self.sets[set], &[]);
        }
    }

    fn take(&mut self, function: usize, first: u16) {
        for (after, _) in &self.lines[function] {
            let set = (usize::from(first) + after) % SETS;
            self.sets[set].retain(|e| (e.1 >> 16) as usize != function);
            self.missed[set] = together(&self.sets[set], &[]);
        }
    }

    /// The first set for `function`, which is in none, with the fewest misses it adds.
    fn best(&self, function: usize) -> u16 {
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        std::iter::repeat_with(|| next.fetch_add(1, Relaxed))
                            .take_while(|first| *first < SETS)
                            .map(|first| (self.added(function, first), first as u16))
                            .min()
                    })
                })
                .collect();
            workers.into_iter().filter_map(|w| w.join().unwrap()).min()
        })
        .unwrap()
        .1
    }

    fn added(&self, function: usize, first: usize) -> i64 {
        self.lines[function]
            .iter()
            .map(|(after, events)| {
                let set = (first + after) % SETS;
                i64::from(together(&self.sets[set], events)) - i64::from(self.missed[set])
            })
            .sum()
    }
}

/// Misses of a cache as large in which every line could go anywhere, for comparison.
fn anywhere(steps: &[Step]) -> u32 {
    let mut last = HashMap::new();
    let mut by_age = BTreeMap::new();
    let mut missed = 0;
    for (now, step) in steps.iter().enumerate() {
        match last.insert(*step, now) {
            Some(before) => {
                by_age.remove(&before);
            }
            None => missed += 1,
        }
        by_age.insert(now, *step);
        if by_age.len() > 2 * SETS {
            let (_, oldest) = by_age.pop_first().unwrap();
            last.remove(&oldest);
        }
    }
    missed
}

/// Places the most used function first, each next one where it does the least harm, and then
/// moves one at a time for as long as that helps. The sets, and the misses.
fn search(
    steps: &[Step],
    count: usize,
    passes: usize,
    mut say: impl FnMut(&str, u32),
) -> (Vec<u16>, u32) {
    let order = by_use(steps, count);
    let mut firsts = vec![0; count];
    let mut sets = Sets::new(steps, count);
    for &function in &order {
        firsts[function] = sets.best(function);
        sets.put(function, firsts[function]);
    }
    say("each where it fits best", sets.all());
    for pass in 1..=passes {
        let before = sets.all();
        for &function in &order {
            let now = sets.all();
            let first = firsts[function];
            sets.take(function, first);
            firsts[function] = sets.best(function);
            sets.put(function, firsts[function]);
            if sets.all() >= now {
                sets.take(function, firsts[function]);
                firsts[function] = first;
                sets.put(function, first);
            }
        }
        say(&format!("moved, pass {pass}"), sets.all());
        if before - sets.all() < before / 2000 {
            break;
        }
    }
    (firsts, sets.all())
}

/// How many lines ran in each function.
fn uses(steps: &[Step], count: usize) -> Vec<u32> {
    let mut uses = vec![0; count];
    for step in steps {
        uses[usize::from(step.0)] += 1;
    }
    uses
}

fn by_use(steps: &[Step], count: usize) -> Vec<usize> {
    let uses = uses(steps, count);
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&f| Reverse(uses[f]));
    order
}

/// A mangled name without its crate's hash, which changes with the crate's version, and without
/// its copy's number.
fn plain(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(at) = rest.find("Cs") {
        out.push_str(&rest[..at + 2]);
        rest = &rest[at + 2..];
        let hash = rest.find(|c: char| !c.is_ascii_alphanumeric());
        if let Some(end) = hash.filter(|&end| rest[end..].starts_with('_')) {
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    // Neither does the number the linker gives a function that several parts hold.
    match out.rsplit_once('.') {
        Some((name, copy)) if copy.bytes().all(|b| b.is_ascii_digit()) => name.into(),
        _ => out,
    }
}

/// The runs of instructions of `pictures`, for a search over more than one run of the program.
pub fn write_runs(pictures: &[Vec<Run>], mut out: impl Write) -> io::Result<()> {
    for picture in pictures {
        out.write_all(&(picture.len() as u32).to_le_bytes())?;
        for Run(first, last) in picture {
            out.write_all(&first.to_le_bytes())?;
            out.write_all(&last.to_le_bytes())?;
        }
    }
    Ok(())
}

/// The pictures [`write_runs`] wrote.
pub fn read_runs(file: &[u8]) -> Vec<Vec<Run>> {
    let words = file.as_chunks().0.iter();
    let mut words = words.map(|word| u32::from_le_bytes(*word));
    let mut pictures = Vec::new();
    while let Some(count) = words.next() {
        let run = |_| Run(words.next().unwrap(), words.next().unwrap());
        pictures.push((0..count).map(run).collect());
    }
    pictures
}

/// `places.txt` for the pictures whose runs are given, and what it does on them: each function's
/// first set, its share of the lines that ran in millionths, its length in lines and its name.
/// `order.py` tells by the two in the middle how much of a later program the search still fits.
pub fn places(pictures: &[Vec<Run>], functions: &[Function]) -> String {
    let runs = pictures.concat();
    let Steps { steps, hot } = Steps::new(&runs, functions);
    let each = |all: u32| all / pictures.len() as u32;
    let lines = runs.iter().flat_map(|&Run(a, b)| a / LINE..=b / LINE);
    let built = count(lines.map(|line| (line as usize % SETS, line)));
    eprintln!(
        "{} pictures, {} functions; misses a picture: as built {}, with lines that go anywhere {}",
        pictures.len(),
        hot.len(),
        each(built),
        each(anywhere(&steps)),
    );
    let (sets, _) = search(&steps, hot.len(), PASSES, |what, all| {
        eprintln!("{what}: {}", each(all));
    });
    let mut out = String::new();
    let uses = uses(&steps, hot.len());
    for function in by_use(&steps, hot.len()) {
        let at = hot[function];
        let share = u64::from(uses[function]) * 1_000_000 / steps.len() as u64;
        let lines = (functions[at + 1].start - functions[at].start).div_ceil(LINE);
        let name = plain(&functions[at].name);
        writeln!(out, "{} {share} {lines} {name}", sets[function]).unwrap();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function(start: u32, name: &str) -> Function {
        Function {
            start,
            name: name.into(),
        }
    }

    /// Three functions a cache apart, called in turn: each pushes the next out of its set.
    #[test]
    fn three_functions_in_one_set_are_pulled_apart() {
        let way = LINE * SETS as u32;
        let functions = [
            function(0, "a"),
            function(way, "b"),
            function(2 * way, "_RNvCs9aZ_1x1c"),
            function(3 * way, "end"),
        ];
        let turn = [0, way, 2 * way].map(|at| Run(at, at + 60));
        let picture: Vec<Run> = turn.repeat(50);
        let steps = Steps::new(&picture, &functions).steps;
        let mut one = Sets::new(&steps, 3);
        (0..3).for_each(|function| one.put(function, 0));
        assert_eq!(one.all(), 150);
        one.take(2, 0);
        assert_eq!(one.all(), 2);
        assert_eq!(anywhere(&steps), 3);
        assert_eq!(search(&steps, 3, 2, |_, _| {}).1, 3);
        let text = places(&[picture], &functions);
        assert_eq!(text.lines().count(), 3);
        assert!(text.contains(" _RNvCs_1x1c\n"));
    }

    #[test]
    fn a_name_loses_its_hashes_and_nothing_else() {
        assert_eq!(plain("_RNvCsAb1_3foo3bar"), "_RNvCs_3foo3bar");
        assert_eq!(plain("_RNvNtCs1_1aECs2_1b"), "_RNvNtCs_1aECs_1b");
        assert_eq!(plain("memcpy"), "memcpy");
        assert_eq!(plain("_RNvCs1_1a1b.4364"), "_RNvCs_1a1b");
    }
}
