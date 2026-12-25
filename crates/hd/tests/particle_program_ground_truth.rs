//! HD's `psys_simplegeom_vp` halves the colour of the quads it draws: the
//! literal it powers with, read out of `EBOOT.elf`
//! (`docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`, "Which program
//! each particle draw binds").
//!
//! **`#[ignore]`d**: it needs the decrypted executable under
//! `data/extracted/ps3/hdfury-eu/`. Run through `just test-data`.

use std::path::Path;

const EBOOT: &str = "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/EBOOT.elf";
/// The vertex program block `psys_simplegeom_vp`.
const PROGRAM: u64 = 0x0092_7f80;
/// Where its literal `(c[211].x, c[211].y)` sits in the block.
const LITERAL: usize = 0x60;

fn be32(blob: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(blob[at..at + 4].try_into().unwrap())
}

fn be64(blob: &[u8], at: usize) -> u64 {
    u64::from_be_bytes(blob[at..at + 8].try_into().unwrap())
}

/// Maps a virtual address through the ELF64 program headers.
fn offset(blob: &[u8], vaddr: u64) -> usize {
    let phoff = be64(blob, 0x20) as usize;
    let size = usize::from(u16::from_be_bytes([blob[0x36], blob[0x37]]));
    let count = usize::from(u16::from_be_bytes([blob[0x38], blob[0x39]]));
    for index in 0..count {
        let at = phoff + index * size;
        let (file, virt, filesz) = (be64(blob, at + 8), be64(blob, at + 16), be64(blob, at + 32));
        if be32(blob, at) == 1 && (virt..virt + filesz).contains(&vaddr) {
            return (file + vaddr - virt) as usize;
        }
    }
    panic!("{vaddr:#x} is in no loaded segment");
}

#[test]
#[ignore = "needs the decrypted HD EBOOT.elf under data/extracted"]
fn the_cannon_quads_colour_scale_is_the_programs_own_literal() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(EBOOT);
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return;
    }
    let blob = std::fs::read(&path).expect("reading the executable");

    let at = offset(&blob, PROGRAM);
    assert_eq!(&blob[at..at + 4], b"SHO\x08");
    let literal = |n: usize| f32::from_bits(be32(&blob, at + LITERAL + 4 * n));
    assert_eq!(literal(1), 2.2, "the decode exponent");
    assert_eq!(oag_hd::race::CANNON_LOOK.quad_rgb_scale, literal(0));
}
