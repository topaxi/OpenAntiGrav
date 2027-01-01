//! The system calls the race makes, answered from the desktop: files from the run's folder,
//! blanks from the model's own clock, buttons from a script.

use crate::lists;
use crate::machine::Machine;
use crate::memory::{TOP, VIDEO, VIDEO_SIZE};
use crate::threads::State;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

#[derive(PartialEq, Clone, Copy)]
pub enum Then {
    GoOn,
    End,
}

const NOT_FOUND: u32 = 0x8001_0002;
const NO_MEMORY: u32 = 0x8002_00d9;
/// The end of the memory a program may ask for: its stack is behind.
const FREE_END: u32 = TOP - 0x10_0000;
const DIRECTORY: u32 = 0x10;
const FILE: u32 = 0x20;
/// The share of a blank's time in which the screen is still said to be blank.
const BLANK_SECONDS: f64 = 0.000_73;

struct Block {
    start: u32,
    size: u32,
    id: u32,
}

struct Entry {
    name: String,
    size: u64,
    kind: u32,
}

pub struct System {
    folder: PathBuf,
    /// What the program writes goes to files whose names begin with this.
    out: String,
    /// The race step at which the race is left by its menu.
    leave_at: u64,
    /// Samples of the audio output's grain, and when the last one given to it has played.
    grain: u32,
    played: f64,
    memory_from: u32,
    blocks: Vec<Block>,
    last_id: u32,
    files: HashMap<u32, File>,
    folders: HashMap<u32, Vec<Entry>>,
    /// Looks at the buttons, and at which of them the race began to be left.
    looks: u64,
    left_at: Option<u64>,
    lists: File,
    list_count: u32,
    list_done: f64,
    interrupt_at: Option<f64>,
    handler: (u32, u32),
}

impl System {
    pub fn new(folder: PathBuf, out: &str, leave_at: u64, end: u32) -> std::io::Result<Self> {
        Ok(Self {
            folder,
            out: out.into(),
            leave_at,
            grain: 0,
            played: 0.0,
            memory_from: end.next_multiple_of(256),
            blocks: Vec::new(),
            last_id: 0,
            files: HashMap::new(),
            folders: HashMap::new(),
            looks: 0,
            left_at: None,
            lists: File::create(format!("{out}.lists"))?,
            list_count: 0,
            list_done: 0.0,
            interrupt_at: None,
            handler: (0, 0),
        })
    }

    /// The handler and its argument, if the graphics have finished a list by now.
    #[inline(always)]
    pub fn interrupt(&mut self, now: f64) -> Option<(u32, u32)> {
        if self.handler.0 == 0 || self.interrupt_at.is_none_or(|at| now < at) {
            return None;
        }
        self.interrupt_at = None;
        Some(self.handler)
    }

    fn id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name.trim_start_matches("ms0:/"))
    }

    pub fn call(&mut self, machine: &mut Machine<'_>, call: usize) -> Then {
        let program = machine.program;
        let name = program.calls[call].as_str();
        let g = &machine.registers.general;
        let [a0, a1, a2, a3, a4] = [g[4], g[5], g[6], g[7], g[8]];
        let clock = machine.costs.clock;
        let blank = machine.costs.blank();
        let mut high = None;
        let result = match name {
            "sceKernelExitGame" => return Then::End,
            "sceKernelGetSystemTimeLow" => (machine.cycles / clock) as u64 as u32,
            "sceKernelGetSystemTimeWide" => {
                let time = (machine.cycles / clock) as u64;
                high = Some((time >> 32) as u32);
                time as u32
            }
            "sceKernelCreateThread" => {
                let stack = self.allocate(a3.max(0x1000));
                let block = self.blocks.iter().find(|b| b.id == stack);
                let top = block.expect("room for a stack");
                machine.threads.create(a1, a2, top.start + top.size) as u32
            }
            "sceKernelStartThread" => {
                machine.start(a0 as usize, a1, a2);
                0
            }
            "sceKernelAllocPartitionMemory" => self.allocate(a3),
            "sceKernelGetBlockHeadAddr" => {
                let block = self.blocks.iter().find(|b| b.id == a0);
                block.map_or(0, |b| b.start)
            }
            "sceKernelFreePartitionMemory" => {
                self.blocks.retain(|b| b.id != a0);
                0
            }
            "sceKernelMaxFreeMemSize" | "sceKernelTotalFreeMemSize" => {
                let used: u32 = self.blocks.iter().map(|b| b.size).sum();
                FREE_END - self.memory_from - used
            }
            "sceKernelDcacheWritebackAll" | "sceKernelDcacheWritebackInvalidateAll" => {
                let changed = machine.data.write_back_all();
                machine.cycles += 1024.0 + changed as f64 * machine.costs.write_back;
                if name.contains("Invalidate") {
                    machine.data = crate::cache::Cache::new();
                }
                0
            }
            "sceKernelDcacheWritebackRange" => {
                machine.cycles += f64::from(a1 / 64) * 8.0;
                for line in (a0 & !63..a0 + a1).step_by(64) {
                    machine.data.write_back(line);
                }
                0
            }
            "sceIoOpen" => {
                let name = machine.memory.string(a0);
                self.open(&name, a1)
            }
            "sceIoClose" => {
                self.files.remove(&a0);
                0
            }
            "sceIoRead" => {
                let into = machine.memory.at(a1, a2 as usize);
                read(self.file(a0), into)
            }
            "sceIoWrite" => {
                let bytes = machine.memory.at(a1, a2 as usize);
                self.file(a0)
                    .write_all(bytes)
                    .expect("the output is written");
                // The race's own mark that its figures are complete.
                if bytes.len() > 6 && bytes.windows(6).any(|w| w == b"\nDONE.") {
                    return Then::End;
                }
                a2
            }
            "sceIoLseek" => {
                let by = (u64::from(a2) | u64::from(a3) << 32) as i64;
                let to = match a4 {
                    0 => SeekFrom::Start(by as u64),
                    1 => SeekFrom::Current(by),
                    _ => SeekFrom::End(by),
                };
                let at = self.file(a0).seek(to).expect("a place in the file");
                high = Some((at >> 32) as u32);
                at as u32
            }
            "sceIoGetstat" => {
                let name = machine.memory.string(a0);
                match std::fs::metadata(self.path(&name)) {
                    Ok(found) => {
                        describe(machine, a1, kind(&found), found.len());
                        0
                    }
                    Err(_) => NOT_FOUND,
                }
            }
            "sceIoDopen" => {
                let name = machine.memory.string(a0);
                self.open_folder(&name).unwrap_or(NOT_FOUND)
            }
            "sceIoDread" => {
                let left = self.folders.get_mut(&a0).expect("an open folder");
                match left.pop() {
                    Some(entry) => {
                        describe(machine, a1, entry.kind, entry.size);
                        let name = machine.memory.at(a1 + 88, 256);
                        name[..entry.name.len()].copy_from_slice(entry.name.as_bytes());
                        name[entry.name.len()] = 0;
                        1
                    }
                    None => 0,
                }
            }
            "sceCtrlPeekBufferPositive" => {
                let buttons = self.buttons(machine.ticks);
                machine.memory.set_word(a0, 0);
                machine.memory.set_word(a0 + 4, buttons);
                // The stick in its middle.
                machine.memory.set_word(a0 + 8, 0x8080);
                1
            }
            "sceDisplayGetVcount" => (machine.cycles / blank) as u32,
            "sceDisplayWaitVblankStart" => {
                wait_until(machine, (machine.cycles / blank).floor() * blank + blank);
                0
            }
            "sceKernelDelayThread" | "sceKernelDelayThreadCB" => {
                wait_until(machine, machine.cycles + f64::from(a0) * clock);
                0
            }
            "sceKernelSleepThread" | "sceKernelSleepThreadCB" => {
                machine.threads.set(State::Waits(f64::INFINITY));
                0
            }
            "sceKernelWaitThreadEnd" => {
                let thread = a0 as usize;
                if !machine.threads.ended(thread) {
                    machine.threads.set(State::WaitsForEnd(thread));
                }
                0
            }
            "sceKernelExitDeleteThread" => {
                machine.threads.set(State::Ended);
                0
            }
            "sceAudioChReserve" => {
                self.grain = a1;
                0
            }
            "sceAudioGetChannelRestLen" => u32::from(machine.cycles < self.played),
            "sceAudioOutputPannedBlocking" => {
                let starts = self.played.max(machine.cycles);
                self.played = starts + f64::from(self.grain) / 44_100.0 * clock * 1e6;
                wait_until(machine, starts);
                self.grain
            }
            "__sceSasCore" => {
                machine.cycles += machine.costs.sound_grain;
                machine.sound += machine.costs.sound_grain;
                machine.data = crate::cache::Cache::new();
                machine.cache = crate::cache::Cache::new();
                0
            }
            "sceDisplayWaitVblank" => {
                if machine.cycles % blank > BLANK_SECONDS * clock * 1e6 {
                    wait_until(machine, (machine.cycles / blank).floor() * blank + blank);
                }
                0
            }
            "sceGeEdramGetAddr" => VIDEO,
            "sceGeEdramGetSize" => VIDEO_SIZE,
            "sceGeSetCallback" => {
                self.handler = (machine.memory.word(a0 + 8), machine.memory.word(a0 + 12));
                0
            }
            "sceGeListEnQueue" => self.list(machine, a0, a1 == 0),
            "sceGeDrawSync" | "sceGeListSync" => {
                if a0 == 0 && machine.cycles < self.list_done {
                    wait_until(machine, self.list_done);
                }
                0
            }
            "scePowerGetCpuClockFrequency" | "scePowerGetCpuClockFrequencyInt" => clock as u32,
            _ => 0,
        };
        machine.registers.general[2] = result;
        if let Some(high) = high {
            machine.registers.general[3] = high;
        }
        Then::GoOn
    }

    /// The first gap that is large enough.
    fn allocate(&mut self, size: u32) -> u32 {
        let size = size.next_multiple_of(256);
        let mut start = self.memory_from;
        self.blocks.sort_by_key(|b| b.start);
        for block in &self.blocks {
            if start + size <= block.start {
                break;
            }
            start = block.start + block.size;
        }
        if start + size > FREE_END {
            return NO_MEMORY;
        }
        let id = self.id();
        self.blocks.push(Block { start, size, id });
        id
    }

    fn file(&mut self, id: u32) -> &mut File {
        self.files.get_mut(&id).expect("an open file")
    }

    fn open(&mut self, name: &str, flags: u32) -> u32 {
        const WRITE: u32 = 2;
        const APPEND: u32 = 0x100;
        const TRUNCATE: u32 = 0x400;
        let file = if flags & WRITE == 0 {
            File::open(self.path(name))
        } else {
            let path = format!("{}.{}", self.out, name.replace('/', "_"));
            File::options()
                .write(flags & APPEND == 0)
                .append(flags & APPEND != 0)
                .create(true)
                .truncate(flags & TRUNCATE != 0)
                .open(path)
        };
        let Ok(file) = file else {
            return NOT_FOUND;
        };
        let id = self.id();
        self.files.insert(id, file);
        id
    }

    fn open_folder(&mut self, name: &str) -> std::io::Result<u32> {
        let entries = std::fs::read_dir(self.path(name))?
            .map(|entry| {
                let entry = entry?;
                let found = std::fs::metadata(entry.path())?;
                Ok(Entry {
                    name: entry.file_name().to_string_lossy().into(),
                    size: found.len(),
                    kind: kind(&found),
                })
            })
            .collect::<std::io::Result<_>>()?;
        let id = self.id();
        self.folders.insert(id, entries);
        Ok(id)
    }

    /// Nothing is pressed until the race is to be left: START, down twice, then CROSS.
    fn buttons(&mut self, ticks: u64) -> u32 {
        const START: u32 = 0x8;
        const DOWN: u32 = 0x40;
        const CROSS: u32 = 0x4000;
        self.looks += 1;
        if ticks < self.leave_at {
            return 0;
        }
        match self.looks - *self.left_at.get_or_insert(self.looks) {
            1 => START,
            3 | 5 => DOWN,
            7 => CROSS,
            _ => 0,
        }
    }

    fn list(&mut self, machine: &mut Machine<'_>, address: u32, whole: bool) -> u32 {
        self.list_count += 1;
        let takes = machine.costs.graphics * machine.costs.clock * 1000.0;
        self.list_done = self.list_done.max(machine.cycles) + takes;
        self.interrupt_at = Some(self.list_done);
        if whole {
            let digest = lists::read(&mut machine.memory, address);
            writeln!(
                self.lists,
                "{} {:016x} {} {:016x} {} {:016x}",
                self.list_count,
                digest.commands,
                digest.words,
                digest.vertices,
                digest.triangles,
                digest.state
            )
            .expect("the output is written");
        }
        self.list_count
    }
}

fn wait_until(machine: &mut Machine<'_>, time: f64) {
    if time > machine.cycles {
        machine.threads.set(State::Waits(time));
    }
}

fn read(file: &mut File, into: &mut [u8]) -> u32 {
    let mut done = 0;
    while done < into.len() {
        match file.read(&mut into[done..]).expect("the file is read") {
            0 => break,
            count => done += count,
        }
    }
    done as u32
}

fn kind(found: &std::fs::Metadata) -> u32 {
    if found.is_dir() { DIRECTORY } else { FILE }
}

fn describe(machine: &mut Machine<'_>, at: u32, kind: u32, size: u64) {
    for (i, word) in [0, kind, size as u32, (size >> 32) as u32]
        .into_iter()
        .enumerate()
    {
        machine.memory.set_word(at + 4 * i as u32, word);
    }
}
