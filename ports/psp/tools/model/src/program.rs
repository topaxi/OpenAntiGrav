//! Loads the program out of an `EBOOT.PBP`: relocates it, finds its functions and gives each
//! imported system call a number.

use crate::memory::{BASE, Memory};

pub struct Function {
    /// From the program's own beginning.
    pub start: u32,
    pub name: String,
}

impl Function {
    pub fn readable(&self) -> String {
        format!("{:#}", rustc_demangle::demangle(&self.name))
    }
}

pub struct Program {
    pub entry: u32,
    /// The size of its code, without the system calls' stubs behind it.
    pub text: u32,
    /// The first address after its data.
    pub end: u32,
    /// By address; the last one, `stubs`, is no function.
    pub functions: Vec<Function>,
    /// Where the race step's clock keeps the part it is in, and whether it runs
    /// (`oag_physics::tick_span`).
    pub part: Option<[u32; 2]>,
    /// The system calls, by the number their stub calls.
    pub calls: Vec<String>,
}

/// Fields of a file at offsets, little endian.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap())
    }

    fn half(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    fn string(&self, at: usize) -> String {
        let end = self.0[at..].iter().position(|b| *b == 0).unwrap();
        String::from_utf8_lossy(&self.0[at..at + end]).into()
    }
}

struct Section {
    kind: u32,
    /// Whether it is in memory as the program runs, which debug sections are not.
    loaded: bool,
    address: u32,
    offset: usize,
    size: usize,
    link: usize,
    /// For relocations, the section they change.
    about: usize,
}

const SYMBOLS: u32 = 2;
const RELOCATIONS: [u32; 2] = [9, 0x7000_00a0];
const FUNCTION: u8 = 2;

impl Program {
    pub fn load(file: &[u8], memory: &mut Memory) -> Self {
        assert!(file.starts_with(b"\0PBP"), "not an EBOOT.PBP");
        let elf = Fields(&file[Fields(file).word(0x20) as usize..]);
        assert!(
            elf.0.starts_with(b"\x7fELF"),
            "the program in it is encrypted or no ELF"
        );
        let segment = elf.word(28) as usize;
        let from = elf.word(segment + 4) as usize;
        let size = elf.word(segment + 16) as usize;
        memory
            .at(BASE, size)
            .copy_from_slice(&elf.0[from..from + size]);

        let table = elf.word(32) as usize;
        let sections: Vec<Section> = (0..usize::from(elf.half(48)))
            .map(|i| table + i * 40)
            .map(|at| Section {
                kind: elf.word(at + 4),
                loaded: elf.word(at + 8) & 2 != 0,
                address: elf.word(at + 12),
                offset: elf.word(at + 16) as usize,
                size: elf.word(at + 20) as usize,
                link: elf.word(at + 24) as usize,
                about: elf.word(at + 28) as usize,
            })
            .collect();
        let text = sections[1].address + sections[1].size as u32;
        let mut functions = vec![Function {
            start: 0,
            name: "start".into(),
        }];
        let mut calls = Vec::new();
        let (mut current, mut counts) = (None, None);
        for section in &sections {
            let entries = |size| (section.offset..section.offset + section.size).step_by(size);
            if RELOCATIONS.contains(&section.kind) && sections[section.about].loaded {
                relocate(
                    memory,
                    entries(8).map(|at| (elf.word(at), elf.word(at + 4))),
                );
            }
            if section.kind != SYMBOLS {
                continue;
            }
            let strings = sections[section.link].offset;
            for at in entries(16).filter(|at| elf.half(at + 14) != 0) {
                let start = elf.word(at + 4);
                let name = elf.string(strings + elf.word(at) as usize);
                if let Some(call) = name
                    .strip_prefix("__")
                    .and_then(|n| n.strip_suffix("_stub"))
                {
                    // `jr $ra` and `syscall` with the call's number.
                    memory.set_word(BASE + start, 0x03e0_0008);
                    memory.set_word(BASE + start + 4, (calls.len() as u32) << 6 | 12);
                    calls.push(call.into());
                }
                if name.contains("9tick_span5timed7CURRENT") {
                    current = Some(BASE + start);
                } else if name.contains("9tick_span5timed6COUNTS") {
                    counts = Some(BASE + start);
                }
                if elf.0[at + 12] & 15 == FUNCTION && start < text {
                    functions.push(Function { start, name });
                }
            }
        }
        functions.push(Function {
            start: text,
            name: "stubs".into(),
        });
        functions.sort_by(|a, b| (a.start, &a.name).cmp(&(b.start, &b.name)));
        functions.dedup_by_key(|f| f.start);
        Self {
            entry: BASE + elf.word(24),
            text,
            end: BASE + elf.word(segment + 20),
            functions,
            part: current
                .zip(counts)
                .map(|(current, counts)| [current, counts]),
            calls,
        }
    }
}

fn relocate(memory: &mut Memory, entries: impl Iterator<Item = (u32, u32)>) {
    // Upper halves wait for the lower half that says whether it carries into them.
    let mut upper: Vec<(u32, u32)> = Vec::new();
    for (at, info) in entries {
        let at = at + BASE;
        let word = memory.word(at);
        match info & 255 {
            0 | 248 => {}
            2 => memory.set_word(at, word.wrapping_add(BASE)),
            4 => {
                let target = (word & 0x03ff_ffff).wrapping_add(BASE >> 2) & 0x03ff_ffff;
                memory.set_word(at, word & 0xfc00_0000 | target);
            }
            5 => upper.push((at, word)),
            6 => {
                let low = i32::from(word as u16 as i16) as u32;
                for (at, word) in upper.drain(..) {
                    let address = (word << 16).wrapping_add(low).wrapping_add(BASE);
                    let half = address.wrapping_add(0x8000) >> 16;
                    memory.set_word(at, word & 0xffff_0000 | half);
                }
                memory.set_word(at, word & 0xffff_0000 | low.wrapping_add(BASE) & 0xffff);
            }
            kind => panic!("relocation of kind {kind}"),
        }
    }
}
