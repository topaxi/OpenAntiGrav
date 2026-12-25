//! Looks for a set of the instruction cache for each hot function, so that functions which run
//! after one another do not push each other out.

use crate::cache::{LINE, SETS};
use crate::program::Function;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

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

/// Misses of the instruction cache with each function in its set of `sets`.
fn misses(steps: &[Step], sets: &[u16]) -> u32 {
    count(steps.iter().map(|&(function, line)| {
        let set = usize::from(sets[usize::from(function)]) + usize::from(line);
        (set % SETS, u32::from(function) << 16 | u32::from(line))
    }))
}

fn count(lines: impl Iterator<Item = (usize, u32)>) -> u32 {
    let mut cache = [[u32::MAX; 2]; SETS];
    let mut missed = 0;
    for (set, line) in lines {
        let [new, old] = &mut cache[set];
        if *new == line {
            continue;
        }
        missed += u32::from(*old != line);
        *old = *new;
        *new = line;
    }
    missed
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

/// The set for `function` with the fewest misses while the others stay, and those misses.
fn best(steps: &[Step], sets: &[u16], function: usize) -> (u32, u16) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut sets = sets.to_vec();
                    let mut best = (u32::MAX, 0);
                    loop {
                        let set = next.fetch_add(1, Relaxed);
                        if set >= SETS {
                            return best;
                        }
                        sets[function] = set as u16;
                        best = best.min((misses(steps, &sets), set as u16));
                    }
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).min()
    })
    .unwrap()
}

/// Places the most used function first, each next one where it does the least harm, and then
/// moves one at a time for as long as that helps.
fn search(steps: &[Step], count: usize, passes: usize, mut say: impl FnMut(&str, u32)) -> Vec<u16> {
    let order = by_use(steps, count);
    let mut sets = vec![0; count];
    let mut placed = vec![false; count];
    for (n, &function) in order.iter().enumerate() {
        placed[function] = true;
        if n == 0 {
            continue;
        }
        let mut among = Vec::new();
        for step in steps {
            if placed[usize::from(step.0)] && among.last() != Some(step) {
                among.push(*step);
            }
        }
        sets[function] = best(&among, &sets, function).1;
    }
    let mut now = misses(steps, &sets);
    say("each where it fits best", now);
    for pass in 1..=passes {
        let before = now;
        for &function in &order {
            let (missed, set) = best(steps, &sets, function);
            if missed < now {
                now = missed;
                sets[function] = set;
            }
        }
        say(&format!("moved, pass {pass}"), now);
        if before - now < before / 2000 {
            break;
        }
    }
    sets
}

fn by_use(steps: &[Step], count: usize) -> Vec<usize> {
    let mut uses = vec![0_u32; count];
    for step in steps {
        uses[usize::from(step.0)] += 1;
    }
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&f| Reverse(uses[f]));
    order
}

/// A mangled name without its crate's hash, which changes with the crate's version.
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
    out + rest
}

/// `places.txt` for the pictures whose runs are given, and what it does on them.
pub fn places(pictures: &[Vec<Run>], functions: &[Function], passes: usize) -> String {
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
    let sets = search(&steps, hot.len(), passes, |what, all| {
        eprintln!("{what}: {}", each(all));
    });
    let mut out = String::new();
    for function in by_use(&steps, hot.len()) {
        let name = plain(&functions[hot[function]].name);
        writeln!(out, "{} {name}", sets[function]).unwrap();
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
        assert_eq!(misses(&steps, &[0, 0, 0]), 150);
        assert_eq!(anywhere(&steps), 3);
        let sets = search(&steps, 3, 2, |_, _| {});
        assert_eq!(misses(&steps, &sets), 3);
        let text = places(&[picture], &functions, 2);
        assert_eq!(text.lines().count(), 3);
        assert!(text.contains(" _RNvCs_1x1c\n"));
    }

    #[test]
    fn a_name_loses_its_hashes_and_nothing_else() {
        assert_eq!(plain("_RNvCsAb1_3foo3bar"), "_RNvCs_3foo3bar");
        assert_eq!(plain("_RNvNtCs1_1aECs2_1b"), "_RNvNtCs_1aECs_1b");
        assert_eq!(plain("memcpy"), "memcpy");
    }
}
