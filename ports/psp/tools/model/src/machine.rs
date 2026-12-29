//! Runs the program's instructions and charges their time.
//!
//! One instruction begins at a time. A value that is not there yet holds up the instruction
//! that wants it, a cache line that is not there holds up everything.

use crate::cache::Cache;
use crate::costs::Costs;
use crate::decode::{Instruction, Op, decode};
use crate::memory::{self, BASE, Memory, TOP};
use crate::profile::{Holds, Profile, Trace, owners};
use crate::program::Program;
use crate::system::{System, Then};
use crate::threads::{State, THREAD_END, Threads};

/// Where an interrupt's function returns to.
const INTERRUPT_END: u32 = 0xdead_1000;
const STACK: u32 = TOP - 0x100;
/// How far above its pointer an address still counts as the stack's.
const STACK_REACH: u32 = 0x1_0000;
/// Room for the stubs behind the code.
const STUBS: u32 = 0x400;

#[derive(Clone)]
pub struct Registers {
    pub general: [u32; 32],
    float: [u32; 32],
    high: u32,
    low: u32,
    float_control: u32,
    condition: bool,
    address: u32,
    next: u32,
}

impl Registers {
    /// A thread's at its first instruction.
    pub fn at(address: u32) -> Self {
        Self {
            general: [0; 32],
            float: [0; 32],
            high: 0,
            low: 0,
            float_control: 0xe00,
            condition: false,
            address,
            next: address + 4,
        }
    }

    #[cfg(test)]
    pub fn address(&self) -> u32 {
        self.address
    }
}

/// When each value can be used.
struct Ready {
    general: [f64; 32],
    float: [f64; 32],
    product: f64,
    condition: f64,
    divider: f64,
}

/// What of a run is wanted.
pub struct Wanted {
    /// The end of the name of the function that is one step of the race.
    pub tick: String,
    /// The first step that is counted.
    pub from: u64,
    /// Another number moves the functions to other places in the cache: how far the time
    /// differs then is the noise of any comparison. 0 leaves them as they are linked.
    pub placement: u64,
    /// Addresses that cost nothing, as if the scratchpad held them.
    pub in_pad: std::ops::Range<u32>,
}

pub struct Machine<'a> {
    pub costs: &'a Costs,
    pub program: &'a Program,
    pub memory: Memory,
    pub registers: Registers,
    pub cycles: f64,
    /// Of these, waited for a blank or for the graphics.
    pub idle: f64,
    /// Of these, the firmware's mixer's.
    pub sound: f64,
    pub instructions: u64,
    pub ticks: u64,
    pub data: Cache,
    pub profile: Profile,
    pub trace: Trace,
    pub threads: Threads,
    ready: Ready,
    /// The address of the instruction that runs.
    here: u32,
    in_pad: std::ops::Range<u32>,
    code: Vec<Instruction>,
    owners: Vec<u32>,
    pub cache: Cache,
    shifts: Vec<u32>,
    tick: usize,
    /// The function the program itself times, one call in several.
    timed: Option<usize>,
    /// The program's step clock runs, and data misses since the instruction began.
    timing: bool,
    data_misses: u64,
    /// Where `memcpy` begins.
    copy: u32,
    from: u64,
    /// The program's functions of the vector unit, which is not modelled.
    vectors: Vec<(u32, fn(f32) -> f32)>,
}

/// A number of its own for each function, a multiple of four.
fn shift(function: usize, placement: u64) -> u32 {
    if placement == 0 {
        return 0;
    }
    let mut z = (function as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z ^= placement.wrapping_mul(0xd134_2543_de82_ef95);
    z ^= z >> 31;
    (z.wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 32) as u32 & !3
}

impl<'a> Machine<'a> {
    pub fn new(
        costs: &'a Costs,
        program: &'a Program,
        mut memory: Memory,
        wanted: &Wanted,
        trace: Trace,
    ) -> Result<Self, String> {
        let code: Vec<_> = (BASE..BASE + program.text + STUBS)
            .step_by(4)
            .map(|at| decode(memory.word(at)))
            .collect();
        let functions = &program.functions;
        let tick = functions
            .iter()
            .position(|f| f.readable().ends_with(&wanted.tick))
            .ok_or_else(|| format!("no function {}", wanted.tick))?;
        let mut general = [0; 32];
        general[29] = STACK;
        general[31] = THREAD_END;
        Ok(Self {
            costs,
            program,
            memory,
            registers: Registers {
                general,
                ..Registers::at(program.entry)
            },
            cycles: 0.0,
            idle: 0.0,
            sound: 0.0,
            instructions: 0,
            ticks: 0,
            data: Cache::new(),
            profile: Profile::new(functions.len()),
            trace,
            threads: Threads::new(),
            ready: Ready {
                general: [0.0; 32],
                float: [0.0; 32],
                product: 0.0,
                condition: 0.0,
                divider: 0.0,
            },
            here: 0,
            in_pad: wanted.in_pad.clone(),
            owners: owners(functions, code.len()),
            code,
            cache: Cache::new(),
            shifts: (0..functions.len())
                .map(|f| shift(f, wanted.placement))
                .collect(),
            tick,
            timed: (functions.iter())
                .position(|f| f.readable().ends_with("<psp_race::Session>::tick")),
            timing: false,
            data_misses: 0,
            copy: (functions.iter())
                .find(|f| f.name == "memcpy")
                .map_or(0, |f| BASE + f.start),
            from: wanted.from,
            vectors: (functions.iter())
                .filter_map(|f| {
                    let answer: fn(f32) -> f32 = match f.name.as_str() {
                        "sinf" => f32::sin,
                        "cosf" => f32::cos,
                        _ => return None,
                    };
                    Some((BASE + f.start, answer))
                })
                .collect(),
        })
    }

    /// Runs to the program's end.
    pub fn run(&mut self, system: &mut System) {
        let mut interrupted: Option<Registers> = None;
        loop {
            if interrupted.is_none()
                && let Some((handler, argument)) = system.interrupt(self.cycles)
            {
                interrupted = Some(self.registers.clone());
                let general = &mut self.registers.general;
                general[4] = 0;
                general[5] = argument;
                general[31] = INTERRUPT_END;
                general[29] -= 512;
                self.jump(handler);
            }
            if self.registers.address == INTERRUPT_END {
                self.registers = interrupted.take().expect("an interrupt ended twice");
            }
            if self.registers.address == THREAD_END {
                self.threads.set(State::Ended);
            }
            if interrupted.is_none() && (self.threads.changed || self.cycles >= self.threads.next) {
                let calls = &mut self.profile.stack;
                let Some(from) = self.threads.choose(self.cycles, &mut self.registers, calls)
                else {
                    return;
                };
                self.idle += from - self.cycles;
                self.cycles = from;
            }
            if self.step(system) == Then::End {
                return;
            }
        }
    }

    /// Starts a thread made earlier, with a copy of `size` bytes at `from` on its stack.
    pub fn start(&mut self, thread: usize, size: u32, from: u32) {
        let (entry, stack) = self.threads.entry(thread);
        let at = stack - size.next_multiple_of(16) - 16;
        let bytes = self
            .memory
            .at(from.max(memory::MAIN), size as usize)
            .to_vec();
        self.memory.at(at, size as usize).copy_from_slice(&bytes);
        let mut registers = self.registers.clone();
        registers.address = entry;
        registers.next = entry + 4;
        registers.float_control = 0xe00;
        registers.general[4] = size;
        registers.general[5] = at;
        registers.general[29] = at - 64;
        registers.general[31] = THREAD_END;
        self.threads.start(thread, registers);
    }

    fn jump(&mut self, address: u32) {
        self.registers.address = address;
        self.registers.next = address + 4;
    }

    /// Where the program is, for a message.
    fn place(&self, address: u32) -> String {
        let at = (address.wrapping_sub(BASE) >> 2) as usize;
        let owner = self.owners.get(at).map(|o| *o as usize);
        let name = owner.map_or("no code".into(), |o| self.program.functions[o].readable());
        format!("{address:08x} {name}")
    }

    fn step(&mut self, system: &mut System) -> Then {
        let here = self.registers.address;
        let at = (here.wrapping_sub(BASE) >> 2) as usize;
        let Some(&instruction) = self.code.get(at) else {
            let from = self.place(self.registers.general[31]);
            panic!("ran away to {here:08x}, to return to {from}");
        };
        let owner = self.owners[at] as usize;
        let began = self.cycles;
        self.data_misses = 0;
        self.here = here;
        if here == self.copy {
            let general = &self.registers.general;
            self.profile.copy(general[31], general[6]);
        }
        self.trace.step(here, owner);
        self.instructions += 1;
        let line = here.wrapping_add(self.shifts[owner]);
        let missed = !self.cache.access(line, false).hit;
        if missed {
            self.cycles += self.costs.instruction_miss;
        }
        self.cycles += self.costs.instruction;
        let waited = self.execute(instruction, here, owner);
        let then = match instruction.op {
            Op::Syscall => {
                self.cycles += self.costs.system_call;
                self.profile.system_call(instruction.value as usize);
                let then = system.call(self, instruction.value as usize);
                self.ready.general = [0.0; 32];
                then
            }
            _ => Then::GoOn,
        };
        if self.profile.on && then == Then::GoOn {
            let counts = &mut self.profile.functions[owner];
            counts.instructions += 1;
            counts.instruction_misses += u64::from(missed);
            counts.float_wait += waited;
            counts.cycles += self.cycles - began;
            if self.timing {
                let spent = self.cycles - began;
                self.profile
                    .step_spent(owner, spent, missed, self.data_misses);
                self.follow_step();
            }
            if missed {
                self.profile.missed(here, None);
            }
        }
        then
    }

    /// Looks which part of a race step the program's own clock is in.
    fn follow_step(&mut self) {
        let Some([current, counts]) = self.program.part else {
            return;
        };
        let runs = self.profile.is_in(self.timed) && self.memory.at(counts, 1)[0] != 0;
        self.timing = runs;
        let part = runs.then(|| self.memory.word(current) as usize);
        self.profile.step_in(part);
    }

    fn wait(&mut self, until: f64) {
        self.cycles = self.cycles.max(until);
    }

    /// A register's value, once it is there.
    #[inline(always)]
    fn get(&mut self, register: u8) -> u32 {
        let at = usize::from(register & 31);
        self.wait(self.ready.general[at]);
        self.registers.general[at]
    }

    #[inline(always)]
    fn set_after(&mut self, register: u8, value: u32, cycles: f64) {
        let at = usize::from(register & 31);
        if at != 0 {
            self.registers.general[at] = value;
            self.ready.general[at] = self.cycles + cycles;
        }
    }

    #[inline(always)]
    fn set(&mut self, register: u8, value: u32) {
        self.set_after(register, value, 0.0);
    }

    #[inline(always)]
    fn float(&mut self, register: u8, waited: &mut f64) -> u32 {
        let at = usize::from(register & 31);
        let until = self.ready.float[at];
        if self.cycles < until {
            *waited += until - self.cycles;
            self.cycles = until;
        }
        self.registers.float[at]
    }

    #[inline(always)]
    fn set_float(&mut self, register: u8, bits: u32, cycles: f64) {
        let at = usize::from(register & 31);
        self.registers.float[at] = bits;
        self.ready.float[at] = self.cycles + cycles;
    }

    /// Charges an access to memory.
    #[inline(always)]
    fn touch(&mut self, address: u32, write: bool, owner: usize) {
        if self.in_pad.contains(&address) {
            return;
        }
        if !memory::cached(address) {
            if !memory::scratchpad(address) {
                self.cycles += self.costs.uncached;
            }
            return;
        }
        let access = self.data.access(address, write);
        if !access.hit {
            self.cycles += self.costs.data_miss;
            self.data_misses += 1;
            if self.profile.on {
                self.profile.functions[owner].data_misses += 1;
                let sp = self.registers.general[29];
                let holds = if address < self.program.end {
                    Holds::Program
                } else if (sp..sp + STACK_REACH).contains(&address) {
                    Holds::Stack
                } else {
                    Holds::Heap
                };
                self.profile.missed(self.here, Some(holds));
            }
            if access.wrote_back {
                self.cycles += self.costs.write_back;
            }
        }
    }

    fn execute(&mut self, i: Instruction, here: u32, owner: usize) -> f64 {
        let mut waited = 0.0;
        // The instruction after a branch runs before the branch takes effect.
        self.registers.address = self.registers.next;
        self.registers.next = self.registers.next.wrapping_add(4);
        match i.op {
            Op::Lb | Op::Lbu | Op::Lh | Op::Lhu | Op::Lw | Op::Lwl | Op::Lwr | Op::Lwc1 => {
                self.load(i, here, owner);
            }
            Op::Sb | Op::Sh | Op::Sw | Op::Swl | Op::Swr | Op::Sc | Op::Swc1 => {
                self.store(i, here, owner, &mut waited);
            }
            Op::Beq
            | Op::Bne
            | Op::Blez
            | Op::Bgtz
            | Op::Bltz
            | Op::Bgez
            | Op::Bltzal
            | Op::Bgezal
            | Op::Bc1f
            | Op::Bc1t => self.branch(i, here),
            Op::J | Op::Jal | Op::Jr | Op::Jalr => self.leave(i, here, owner),
            Op::Mult
            | Op::Multu
            | Op::Madd
            | Op::Maddu
            | Op::Msub
            | Op::Msubu
            | Op::Div
            | Op::Divu => self.multiply(i),
            Op::Mfhi | Op::Mflo => {
                self.wait(self.ready.product);
                let (high, low) = (self.registers.high, self.registers.low);
                self.set(i.rd, if i.op == Op::Mfhi { high } else { low });
            }
            Op::Mthi => self.registers.high = self.get(i.rs),
            Op::Mtlo => self.registers.low = self.get(i.rs),
            Op::Mfc1 => {
                let bits = self.float(i.rd, &mut waited);
                self.set_after(i.rt, bits, self.costs.load_use);
            }
            Op::Mtc1 => {
                let bits = self.get(i.rt);
                self.set_float(i.rd, bits, self.costs.load_use);
            }
            Op::Cfc1 => {
                let condition = u32::from(self.registers.condition) << 23;
                self.set(i.rt, self.registers.float_control & !(1 << 23) | condition);
            }
            Op::Ctc1 => {
                let control = self.registers.general[usize::from(i.rt)];
                self.registers.float_control = control;
                self.registers.condition = control >> 23 & 1 == 1;
            }
            Op::AddS
            | Op::SubS
            | Op::MulS
            | Op::DivS
            | Op::SqrtS
            | Op::AbsS
            | Op::MovS
            | Op::NegS
            | Op::RoundW
            | Op::TruncW
            | Op::CeilW
            | Op::FloorW
            | Op::CvtW
            | Op::CvtS
            | Op::Compare => self.arithmetic_of_floats(i, &mut waited),
            Op::Sync => self.cycles += self.costs.sync,
            Op::Syscall | Op::Cache => {}
            Op::Teq => {
                let general = &self.registers.general;
                if general[usize::from(i.rs)] == general[usize::from(i.rt)] {
                    panic!("the program trapped at {}", self.place(here));
                }
            }
            Op::Break => panic!("the program stopped itself at {}", self.place(here)),
            Op::Unknown if self.vector(here, owner) => {}
            Op::Unknown => {
                let word = self.memory.word(here);
                panic!("unknown instruction {word:08x} at {}", self.place(here));
            }
            _ => self.arithmetic(i),
        }
        waited
    }

    /// Answers a function of the vector unit as a whole, from its first instruction of it.
    fn vector(&mut self, here: u32, owner: usize) -> bool {
        let start = BASE + self.program.functions[owner].start;
        let Some((_, answer)) = self.vectors.iter().find(|v| v.0 == start) else {
            return false;
        };
        debug_assert!(here < start + 64);
        let value = answer(f32::from_bits(self.registers.float[12]));
        self.set_float(0, value.to_bits(), self.costs.vector);
        self.jump(self.registers.general[31]);
        self.profile
            .returned(self.registers.general[31], self.cycles);
        true
    }

    fn arithmetic(&mut self, i: Instruction) {
        let value = i.value as u32;
        let (into, result) = match i.op {
            Op::Lui => (i.rt, value),
            Op::Addi => (i.rt, self.get(i.rs).wrapping_add(value)),
            Op::Slti => (i.rt, u32::from((self.get(i.rs) as i32) < i.value)),
            Op::Sltiu => (i.rt, u32::from(self.get(i.rs) < value)),
            Op::Andi => (i.rt, self.get(i.rs) & value),
            Op::Ori => (i.rt, self.get(i.rs) | value),
            Op::Xori => (i.rt, self.get(i.rs) ^ value),
            Op::Ext => {
                let (at, last) = (value & 255, value >> 8);
                (i.rt, self.get(i.rs) >> at & (!0 >> (31 - last)))
            }
            Op::Ins => {
                let (at, last) = (value & 255, value >> 8);
                let mask = (!0_u32 >> (31 - (last - at))) << at;
                (i.rt, self.get(i.rs) << at & mask | self.get(i.rt) & !mask)
            }
            Op::Sll => (i.rd, self.get(i.rt) << value),
            Op::Srl => (i.rd, self.get(i.rt) >> value),
            Op::Sra => (i.rd, (self.get(i.rt) as i32 >> value) as u32),
            Op::Rotr => (i.rd, self.get(i.rt).rotate_right(value)),
            Op::Seb => (i.rd, i32::from(self.get(i.rt) as i8) as u32),
            Op::Seh => (i.rd, i32::from(self.get(i.rt) as i16) as u32),
            Op::Wsbw => (i.rd, self.get(i.rt).swap_bytes()),
            Op::Wsbh => (i.rd, self.get(i.rt).swap_bytes().rotate_left(16)),
            Op::Bitrev => (i.rd, self.get(i.rt).reverse_bits()),
            _ => {
                let (a, b) = (self.get(i.rs), self.get(i.rt));
                let (signed_a, signed_b) = (a as i32, b as i32);
                let result = match i.op {
                    Op::Add => a.wrapping_add(b),
                    Op::Sub => a.wrapping_sub(b),
                    Op::And => a & b,
                    Op::Or => a | b,
                    Op::Xor => a ^ b,
                    Op::Nor => !(a | b),
                    Op::Slt => u32::from(signed_a < signed_b),
                    Op::Sltu => u32::from(a < b),
                    Op::Max => signed_a.max(signed_b) as u32,
                    Op::Min => signed_a.min(signed_b) as u32,
                    Op::Clz => a.leading_zeros(),
                    Op::Clo => a.leading_ones(),
                    Op::Sllv => b << (a & 31),
                    Op::Srlv => b >> (a & 31),
                    Op::Rotrv => b.rotate_right(a & 31),
                    Op::Srav => (signed_b >> (a & 31)) as u32,
                    Op::Movz if b == 0 => a,
                    Op::Movn if b != 0 => a,
                    Op::Movz | Op::Movn => return,
                    op => unreachable!("{op:?}"),
                };
                (i.rd, result)
            }
        };
        self.set(into, result);
    }

    fn multiply(&mut self, i: Instruction) {
        let (a, b) = (self.get(i.rs), self.get(i.rt));
        let (signed_a, signed_b) = (a as i32, b as i32);
        let registers = &mut self.registers;
        if matches!(i.op, Op::Div | Op::Divu) {
            let result = if i.op == Op::Divu {
                a.checked_div(b).zip(a.checked_rem(b))
            } else {
                (b != 0).then(|| {
                    let rest = signed_a.wrapping_rem(signed_b);
                    (signed_a.wrapping_div(signed_b) as u32, rest as u32)
                })
            };
            if let Some(result) = result {
                (registers.low, registers.high) = result;
            }
            self.ready.product = self.cycles + self.costs.divide;
            return;
        }
        let before = u64::from(registers.high) << 32 | u64::from(registers.low);
        let product = match i.op {
            Op::Multu | Op::Maddu | Op::Msubu => u64::from(a) * u64::from(b),
            _ => (i64::from(signed_a) * i64::from(signed_b)) as u64,
        };
        let result = match i.op {
            Op::Madd | Op::Maddu => before.wrapping_add(product),
            Op::Msub | Op::Msubu => before.wrapping_sub(product),
            _ => product,
        };
        registers.high = (result >> 32) as u32;
        registers.low = result as u32;
        self.ready.product = self.cycles + self.costs.multiply;
    }

    fn branch(&mut self, i: Instruction, here: u32) {
        let taken = match i.op {
            Op::Bc1f | Op::Bc1t => {
                self.wait(self.ready.condition);
                self.registers.condition == (i.op == Op::Bc1t)
            }
            Op::Beq => self.get(i.rs) == self.get(i.rt),
            Op::Bne => self.get(i.rs) != self.get(i.rt),
            _ => {
                let value = self.get(i.rs) as i32;
                if matches!(i.op, Op::Bltzal | Op::Bgezal) {
                    self.set(31, here + 8);
                }
                match i.op {
                    Op::Blez => value <= 0,
                    Op::Bgtz => value > 0,
                    Op::Bltz | Op::Bltzal => value < 0,
                    _ => value >= 0,
                }
            }
        };
        if taken {
            self.registers.next = here.wrapping_add(4).wrapping_add(i.value as u32);
            self.cycles += self.costs.taken_branch;
        } else if i.likely {
            self.jump(here + 8);
            self.cycles += 1.0;
        }
    }

    fn leave(&mut self, i: Instruction, here: u32, owner: usize) {
        let to = match i.op {
            Op::J | Op::Jal => i.value as u32 | here & 0xf000_0000,
            _ => self.get(i.rs),
        };
        self.registers.next = to;
        if i.op == Op::Jal {
            self.set(31, here + 8);
        } else if i.op == Op::Jalr {
            self.set(i.rd, here + 8);
        }
        self.cycles += self.costs.taken_branch;
        if i.op == Op::Jr && i.rs == 31 {
            self.profile.returned(to, self.cycles);
        }
        if matches!(i.op, Op::Jal | Op::Jalr) {
            let at = (to.wrapping_sub(BASE) >> 2) as usize;
            let Some(function) = self.owners.get(at).map(|o| *o as usize) else {
                return;
            };
            if function == self.tick && to - BASE == self.program.functions[function].start {
                self.ticks += 1;
                self.trace.tick(self.ticks);
                self.profile.on |= self.ticks >= self.from;
            }
            self.profile.call(function, owner, here + 8, self.cycles);
            if Some(function) == self.timed && self.profile.on {
                self.follow_step();
            }
        }
    }

    fn address(&mut self, i: Instruction, here: u32, size: u32) -> u32 {
        let address = self.get(i.rs).wrapping_add(i.value as u32);
        if !address.is_multiple_of(size) {
            panic!("unaligned {address:08x} at {}", self.place(here));
        }
        address
    }

    fn load(&mut self, i: Instruction, here: u32, owner: usize) {
        let size = match i.op {
            Op::Lh | Op::Lhu => 2,
            Op::Lw | Op::Lwc1 => 4,
            _ => 1,
        };
        let address = self.address(i, here, size);
        let part = matches!(i.op, Op::Lwl | Op::Lwr);
        let old = if part { self.get(i.rt) } else { 0 };
        self.touch(address, false, owner);
        let word = self.memory.word(address & !3);
        let bits = (address & 3) * 8;
        let value = match i.op {
            Op::Lb => i32::from((word >> bits) as i8) as u32,
            Op::Lbu => word >> bits & 0xff,
            Op::Lh => i32::from((word >> bits) as i16) as u32,
            Op::Lhu => word >> bits & 0xffff,
            Op::Lwl => {
                let up = 24 - bits;
                word << up | old & ((1 << up) - 1)
            }
            Op::Lwr => word >> bits | old & !(!0 >> bits),
            _ => word,
        };
        if i.op == Op::Lwc1 {
            self.set_float(i.rt, value, self.costs.load_use);
        } else {
            self.set_after(i.rt, value, self.costs.load_use);
        }
    }

    /// A store does not wait for the value it stores, except for a float.
    fn store(&mut self, i: Instruction, here: u32, owner: usize, waited: &mut f64) {
        let size = match i.op {
            Op::Sh => 2,
            Op::Sw | Op::Sc | Op::Swc1 => 4,
            _ => 1,
        };
        let address = self.address(i, here, size);
        let value = if i.op == Op::Swc1 {
            self.float(i.rt, waited)
        } else {
            self.registers.general[usize::from(i.rt)]
        };
        self.touch(address, true, owner);
        let bits = (address & 3) * 8;
        if matches!(i.op, Op::Swl | Op::Swr) {
            let whole = address & !3;
            let old = self.memory.word(whole);
            let word = if i.op == Op::Swl {
                let down = 24 - bits;
                value >> down | old & !(!0 >> down)
            } else {
                value << bits | old & ((1 << bits) - 1)
            };
            self.memory.set_word(whole, word);
            return;
        }
        let size = size as usize;
        let bytes = value.to_le_bytes();
        self.memory
            .at(address, size)
            .copy_from_slice(&bytes[..size]);
        if i.op == Op::Sc {
            self.set(i.rt, 1);
        }
    }

    fn arithmetic_of_floats(&mut self, i: Instruction, waited: &mut f64) {
        let bits = self.float(i.rd, waited);
        let a = f32::from_bits(bits);
        let b = if matches!(
            i.op,
            Op::AddS | Op::SubS | Op::MulS | Op::DivS | Op::Compare
        ) {
            f32::from_bits(self.float(i.rt, waited))
        } else {
            0.0
        };
        let Costs {
            float_op,
            float_divide,
            float_compare,
            ..
        } = *self.costs;
        if matches!(i.op, Op::DivS | Op::SqrtS) {
            self.wait(self.ready.divider);
            self.ready.divider = self.cycles + float_divide;
        }
        let (result, cycles) = match i.op {
            Op::AddS => ((a + b).to_bits(), float_op),
            Op::SubS => ((a - b).to_bits(), float_op),
            Op::MulS => ((a * b).to_bits(), float_op),
            Op::DivS => ((a / b).to_bits(), float_divide),
            Op::SqrtS => (a.sqrt().to_bits(), float_divide),
            Op::AbsS => (bits & 0x7fff_ffff, 0.0),
            Op::NegS => (bits ^ 0x8000_0000, 0.0),
            Op::MovS => (bits, 0.0),
            Op::CvtS => ((bits as i32 as f32).to_bits(), float_op),
            Op::Compare => {
                let mode = i.value;
                self.registers.condition = mode & 1 != 0 && (a.is_nan() || b.is_nan())
                    || mode & 2 != 0 && a == b
                    || mode & 4 != 0 && a < b;
                self.ready.condition = self.cycles + float_compare;
                return;
            }
            _ => (self.whole(i.op, a), float_op),
        };
        self.set_float(i.rs, result, cycles);
    }

    /// A float as a whole number, rounded as `op` says.
    fn whole(&self, op: Op, value: f32) -> u32 {
        let way = match op {
            Op::RoundW => 0,
            Op::TruncW => 1,
            Op::CeilW => 2,
            Op::FloorW => 3,
            _ => self.registers.float_control & 3,
        };
        let rounded = match way {
            0 => value.round_ties_even(),
            1 => value.trunc(),
            2 => value.ceil(),
            _ => value.floor(),
        };
        if rounded.is_nan() {
            i32::MAX as u32
        } else {
            rounded as i32 as u32
        }
    }
}
