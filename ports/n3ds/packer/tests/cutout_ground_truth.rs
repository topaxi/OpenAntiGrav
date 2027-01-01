//! A packed circuit's cutout draws keep their pictures.

use std::process::Command;

use oag_console_pack as pack;

/// Red if a cutout's test reference is above every texel of its own texture, which draws
/// nothing: Pure's speed pads peak near a quarter of full alpha and ask for reference 0.
#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn every_cutout_of_a_pure_circuit_passes_its_own_alpha_test() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let dir = oag_testdata::scratch::dir("pure-cutouts");
    let out = dir.path().join("circuit.pack");
    let done = Command::new(env!("CARGO_BIN_EXE_n3ds-packer"))
        .arg(format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
        .arg(r"Data\Environments\12_Sol_2\track.vex")
        .arg(&out)
        .status()
        .expect("packer runs");
    assert!(done.success(), "{done}");

    let bytes = std::fs::read(&out).expect("the pack");
    let built = pack::read(&bytes).expect("the pack reads");
    let mut cutouts = 0;
    for draw in built.draws.iter().filter(|d| d.list == pack::List::Cutout) {
        let Some(texture) = built.pica.textures.get(usize::from(draw.texture)) else {
            continue;
        };
        cutouts += 1;
        let peak = match texture.format {
            pack::PicaFormat::Rgb565 => u8::MAX,
            pack::PicaFormat::Rgba4444 => texture.levels[0]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|texel| (texel[0] & 0xf) * 17)
                .max()
                .unwrap_or(0),
        };
        let reference = built.materials[usize::from(draw.material)].alpha_ref;
        assert!(
            (reference * 255.0) as u8 <= peak.saturating_sub(1),
            "a cutout keeps none of its texture: reference {reference}, peak alpha {peak}"
        );
    }
    assert!(cutouts > 0, "the circuit has no textured cutout");
}
