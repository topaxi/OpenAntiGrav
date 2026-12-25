//! The processor's instructions, as far as programs of ours use them.

#[derive(Clone, Copy, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Op {
    Unknown,
    Sll, Srl, Sra, Rotr, Sllv, Srlv, Rotrv, Srav, Add, Sub, And, Or, Xor, Nor, Slt, Sltu, Max, Min,
    Clz, Clo, Movz, Movn, Ext, Ins, Seb, Seh, Wsbh, Wsbw, Bitrev,
    Addi, Slti, Sltiu, Andi, Ori, Xori, Lui,
    Mfhi, Mthi, Mflo, Mtlo, Mult, Multu, Div, Divu, Madd, Maddu, Msub, Msubu,
    J, Jal, Jr, Jalr, Beq, Bne, Blez, Bgtz, Bltz, Bgez, Bltzal, Bgezal, Bc1f, Bc1t,
    Syscall, Break, Sync, Teq, Cache,
    Lb, Lbu, Lh, Lhu, Lw, Lwl, Lwr, Sb, Sh, Sw, Swl, Swr, Sc, Lwc1, Swc1,
    Mfc1, Mtc1, Cfc1, Ctc1,
    AddS, SubS, MulS, DivS, SqrtS, AbsS, MovS, NegS,
    RoundW, TruncW, CeilW, FloorW, CvtW, CvtS, Compare,
}

/// An instruction. For arithmetic on floats `rs` is where the result goes, `rd` and `rt` are
/// what it is worked out from.
#[derive(Clone, Copy)]
pub struct Instruction {
    pub op: Op,
    pub rs: u8,
    pub rt: u8,
    pub rd: u8,
    pub value: i32,
    /// A branch that skips the instruction after it when it is not taken.
    pub likely: bool,
}

/// The branch of a word, and whether it is a likely one.
fn branch(op: u32, rs: u32, rt: u32) -> Option<(Op, bool)> {
    Some(match (op, rs, rt) {
        (1, _, 0 | 2) => (Op::Bltz, rt == 2),
        (1, _, 1 | 3) => (Op::Bgez, rt == 3),
        (1, _, 16) => (Op::Bltzal, false),
        (1, _, 17) => (Op::Bgezal, false),
        (4 | 20, ..) => (Op::Beq, op == 20),
        (5 | 21, ..) => (Op::Bne, op == 21),
        (6 | 22, ..) => (Op::Blez, op == 22),
        (7 | 23, ..) => (Op::Bgtz, op == 23),
        (17, 8, 0 | 2) => (Op::Bc1f, rt == 2),
        (17, 8, 1 | 3) => (Op::Bc1t, rt == 3),
        _ => return None,
    })
}

fn special(function: u32, rs: u32, shift: u32) -> Op {
    match function {
        0 => Op::Sll,
        2 if rs == 1 => Op::Rotr,
        2 => Op::Srl,
        3 => Op::Sra,
        4 => Op::Sllv,
        6 if shift == 1 => Op::Rotrv,
        6 => Op::Srlv,
        7 => Op::Srav,
        8 => Op::Jr,
        9 => Op::Jalr,
        10 => Op::Movz,
        11 => Op::Movn,
        12 => Op::Syscall,
        13 => Op::Break,
        15 => Op::Sync,
        16 => Op::Mfhi,
        17 => Op::Mthi,
        18 => Op::Mflo,
        19 => Op::Mtlo,
        22 => Op::Clz,
        23 => Op::Clo,
        24 => Op::Mult,
        25 => Op::Multu,
        26 => Op::Div,
        27 => Op::Divu,
        28 => Op::Madd,
        29 => Op::Maddu,
        32 | 33 => Op::Add,
        34 | 35 => Op::Sub,
        36 => Op::And,
        37 => Op::Or,
        38 => Op::Xor,
        39 => Op::Nor,
        42 => Op::Slt,
        43 => Op::Sltu,
        44 => Op::Max,
        45 => Op::Min,
        46 => Op::Msub,
        47 => Op::Msubu,
        52 => Op::Teq,
        _ => Op::Unknown,
    }
}

fn float(function: u32) -> Op {
    match function {
        0 => Op::AddS,
        1 => Op::SubS,
        2 => Op::MulS,
        3 => Op::DivS,
        4 => Op::SqrtS,
        5 => Op::AbsS,
        6 => Op::MovS,
        7 => Op::NegS,
        12 => Op::RoundW,
        13 => Op::TruncW,
        14 => Op::CeilW,
        15 => Op::FloorW,
        36 => Op::CvtW,
        48.. => Op::Compare,
        _ => Op::Unknown,
    }
}

fn immediate(op: u32) -> Op {
    match op {
        8 | 9 => Op::Addi,
        10 => Op::Slti,
        11 => Op::Sltiu,
        12 => Op::Andi,
        13 => Op::Ori,
        14 => Op::Xori,
        15 => Op::Lui,
        32 => Op::Lb,
        33 => Op::Lh,
        34 => Op::Lwl,
        35 | 48 => Op::Lw,
        36 => Op::Lbu,
        37 => Op::Lhu,
        38 => Op::Lwr,
        40 => Op::Sb,
        41 => Op::Sh,
        42 => Op::Swl,
        43 => Op::Sw,
        46 => Op::Swr,
        47 => Op::Cache,
        49 => Op::Lwc1,
        56 => Op::Sc,
        57 => Op::Swc1,
        _ => Op::Unknown,
    }
}

pub fn decode(word: u32) -> Instruction {
    let field = |at: u32| word >> at & 31;
    let (rs, rt, rd, shift) = (field(21), field(16), field(11), field(6));
    let signed = i32::from(word as u16 as i16);
    let make = |op, value| Instruction {
        op,
        rs: rs as u8,
        rt: rt as u8,
        rd: rd as u8,
        value,
        likely: false,
    };
    let of_float = |op, value| Instruction {
        rs: shift as u8,
        ..make(op, value)
    };
    let op = word >> 26;
    if let Some((op, likely)) = branch(op, rs, rt) {
        return Instruction {
            likely,
            ..make(op, signed << 2)
        };
    }
    let function = word & 63;
    match op {
        0 if function == 12 => make(Op::Syscall, (word >> 6 & 0xf_ffff) as i32),
        0 => make(special(function, rs, shift), shift as i32),
        2 => make(Op::J, (word << 2 & 0x0fff_ffff) as i32),
        3 => make(Op::Jal, (word << 2 & 0x0fff_ffff) as i32),
        12..=14 => make(immediate(op), signed & 0xffff),
        15 => make(Op::Lui, signed << 16),
        17 => match rs {
            0 => make(Op::Mfc1, 0),
            2 => make(Op::Cfc1, 0),
            4 => make(Op::Mtc1, 0),
            6 => make(Op::Ctc1, 0),
            16 => of_float(float(function), (function & 15) as i32),
            20 => of_float(Op::CvtS, 0),
            _ => make(Op::Unknown, 0),
        },
        31 => {
            let place = (shift | rd << 8) as i32;
            match (function, shift) {
                (0, _) => make(Op::Ext, place),
                (4, _) => make(Op::Ins, place),
                (32, 2) => make(Op::Wsbh, 0),
                (32, 3) => make(Op::Wsbw, 0),
                (32, 16) => make(Op::Seb, 0),
                (32, 20) => make(Op::Bitrev, 0),
                (32, 24) => make(Op::Seh, 0),
                _ => make(Op::Unknown, 0),
            }
        }
        _ => make(immediate(op), signed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_become_their_instructions() {
        // addiu $sp, $sp, -32; beql $a0, $zero, +8; add.s $f2, $f0, $f1.
        let add = decode(0x27bd_ffe0);
        assert_eq!((add.op, add.rs, add.rt, add.value), (Op::Addi, 29, 29, -32));
        let likely = decode(0x5080_0002);
        assert_eq!((likely.op, likely.likely, likely.value), (Op::Beq, true, 8));
        let sum = decode(0x4601_0080);
        assert_eq!((sum.op, sum.rs, sum.rd, sum.rt), (Op::AddS, 2, 0, 1));
    }
}
