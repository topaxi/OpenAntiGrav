//! The program's threads: the one with the smallest number for its priority runs, until it waits.

use crate::machine::Registers;
use crate::profile::Stack;

/// Where the first function of a thread returns to.
pub const THREAD_END: u32 = 0xdead_0000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ended,
    Ready,
    /// Until this time, in cycles.
    Waits(f64),
    WaitsForEnd(usize),
}

pub struct Thread {
    pub entry: u32,
    pub priority: u32,
    pub stack: u32,
    pub state: State,
    registers: Option<Registers>,
    calls: Stack,
}

pub struct Threads {
    all: Vec<Thread>,
    now: usize,
    /// The first time at which one that waits goes on.
    pub next: f64,
    /// Another may have to run.
    pub changed: bool,
}

impl Threads {
    /// With the one that starts the program, which is number 0.
    pub fn new() -> Self {
        let mut threads = Self {
            all: Vec::new(),
            now: 0,
            next: f64::INFINITY,
            changed: false,
        };
        threads.create(0, 0, 0);
        threads.all[0].state = State::Ready;
        threads
    }

    pub fn create(&mut self, entry: u32, priority: u32, stack: u32) -> usize {
        self.all.push(Thread {
            entry,
            priority,
            stack,
            state: State::Ended,
            registers: None,
            calls: Stack::default(),
        });
        self.all.len() - 1
    }

    pub fn entry(&self, thread: usize) -> (u32, u32) {
        (self.all[thread].entry, self.all[thread].stack)
    }

    pub fn start(&mut self, thread: usize, registers: Registers) {
        self.all[thread].registers = Some(registers);
        self.all[thread].state = State::Ready;
        self.changed = true;
    }

    /// The running thread's new state.
    pub fn set(&mut self, state: State) {
        self.all[self.now].state = state;
        if state == State::Ended {
            for thread in &mut self.all {
                if thread.state == State::WaitsForEnd(self.now) {
                    thread.state = State::Ready;
                }
            }
        }
        self.changed = true;
    }

    pub fn ended(&self, thread: usize) -> bool {
        self.all[thread].state == State::Ended
    }

    /// Puts the thread that is to run into `registers` and `calls`. The time it runs from,
    /// later than `now` where every thread waits; `None` where none will ever run.
    pub fn choose(
        &mut self,
        now: f64,
        registers: &mut Registers,
        calls: &mut Stack,
    ) -> Option<f64> {
        self.changed = false;
        let mut from = now;
        let next = loop {
            self.next = f64::INFINITY;
            for thread in &mut self.all {
                match thread.state {
                    State::Waits(until) if until <= from => thread.state = State::Ready,
                    State::Waits(until) => self.next = self.next.min(until),
                    _ => {}
                }
            }
            let ready = (0..self.all.len()).filter(|t| self.all[*t].state == State::Ready);
            if let Some(next) = ready.min_by_key(|t| self.all[*t].priority) {
                break next;
            }
            if self.next == f64::INFINITY {
                return None;
            }
            from = self.next;
        };
        if self.now != next {
            let last = &mut self.all[self.now];
            last.registers = Some(registers.clone());
            last.calls = std::mem::take(calls);
            let thread = &mut self.all[next];
            *registers = thread.registers.take().expect("a started thread");
            *calls = std::mem::take(&mut thread.calls);
            self.now = next;
        }
        Some(from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registers(address: u32) -> Registers {
        Registers::at(address)
    }

    #[test]
    fn the_thread_ahead_runs_until_it_waits_and_time_passes_when_all_do() {
        let mut threads = Threads::new();
        let (mut now, mut calls) = (registers(1), Stack::default());
        let race = threads.create(0, 32, 0);
        let sound = threads.create(0, 16, 0);
        threads.start(race, registers(2));
        threads.start(sound, registers(3));
        threads.set(State::Ended);
        assert_eq!(threads.choose(0.0, &mut now, &mut calls), Some(0.0));
        assert_eq!(now.address(), 3);
        threads.set(State::Waits(50.0));
        assert_eq!(threads.choose(10.0, &mut now, &mut calls), Some(10.0));
        assert_eq!(now.address(), 2);
        threads.set(State::WaitsForEnd(sound));
        assert_eq!(threads.choose(20.0, &mut now, &mut calls), Some(50.0));
        assert_eq!(now.address(), 3);
        threads.set(State::Ended);
        threads.choose(60.0, &mut now, &mut calls);
        assert_eq!(now.address(), 2);
    }
}
