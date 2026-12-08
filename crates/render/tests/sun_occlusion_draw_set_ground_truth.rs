//! Which of a 2048 circuit's submeshes a craft's sun-occlusion map is drawn from, and in what
//! order, against the original's own draw list.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship. Run it with `just test-data`.
//!
//! The original draws slot 0 of its atlas from the mesh objects named `wohdtrack` whose authored
//! sphere is within 10 units of the sun's line through the craft, in table order, each object's
//! lightmapped submeshes in their own order. RenderDoc on Vita3K read the index counts of those
//! draws on Moa Therma's and Ubermall's grid frames
//! (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Which sub-meshes the pass draws").
//! The craft and sun below are ours' player on the same pairs' grid frame, as
//! `OAG_DUMP_SUN_OCCLUSION` logs them. Testing each draw's own bounds instead, in list order,
//! picks 42 draws on Moa Therma and over 50 on Ubermall, and a late roof or floor patch overwrites
//! the lit road. These two lists arrive in order either way; the order rule is
//! `occlusion::tests::listed_objects_draw_in_list_order_then_index_order_whatever_their_blend`.

use std::path::Path;

use oag_core::math::Vec3;
use oag_mesh::mesh::Model;
use oag_mesh::mesh::rcs::psp2;
use oag_render::shadow::occlusion;

/// `(archive, environment directory)` of a circuit, built with its textures.
fn build(archive: &str, circuit: &str) -> Option<Model> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    let (pack, base) = (root.join(archive), root.join("base/PSP2/data.psarc"));
    if !pack.exists() || !base.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} or {} is missing",
            pack.display(),
            base.display()
        );
        println!("skipping: {} not present", root.display());
        return None;
    }
    let open =
        |p: &Path| oag_assets::psarc::Archive::open(p.to_str().expect("utf-8")).expect("opens");
    let (mut pack, mut base) = (open(&pack), open(&base));
    let path = format!("data/art/published/DLC1/environments/{circuit}/track.rcsmodel");
    let blob = pack.read_path(&path).expect("model");
    let (model, _) = psp2::build(circuit, &blob, None, &mut |p| {
        pack.read_path(p).or_else(|_| base.read_path(p)).ok()
    })
    .expect("builds");
    Some(model)
}

/// The index count of each draw the pass takes for a craft at `craft` under `sun`, in order.
fn drawn(model: &Model, craft: [f32; 3], sun: [f32; 3]) -> Vec<usize> {
    occlusion::select_draws(
        [
            &model.draws,
            &model.alpha_tested_draws,
            &model.transparent_draws,
        ],
        &model.sun_occlusion_chunks,
        Vec3::from_array(craft),
        Vec3::from_array(sun).normalize(),
    )
    .into_iter()
    .map(|draw| draw.range.len())
    .collect()
}

#[test]
#[ignore = "needs the 2048 packages under data/extracted/vita/"]
fn moa_therma_s_grid_draws_the_seven_submeshes_the_original_drew_in_its_order() {
    let Some(model) = build("dlc1/PSP2/dlc1.psarc", "Moa_Therma") else {
        return;
    };
    assert_eq!(
        drawn(
            &model,
            [-385.551_67, 2.155_792_5, 127.080_9],
            [0.499_999_94, 0.707_106_95, 0.499_999_94],
        ),
        [612, 348, 1692, 444, 120, 60, 60],
        "the original's capture: mesh object 1's five lightmapped submeshes, then objects 45 and 89"
    );
}

#[test]
#[ignore = "needs the 2048 packages under data/extracted/vita/"]
fn ubermall_s_grid_draws_the_six_submeshes_the_original_drew_in_its_order() {
    let Some(model) = build("dlc1/PSP2/dlc1.psarc", "Ubermall") else {
        return;
    };
    assert_eq!(
        drawn(
            &model,
            [55.204_75, 138.546_59, -211.708_11],
            [-0.0, 0.999_967_9, -0.008_007_751],
        ),
        [72, 882, 174, 426, 2274, 144],
        "the original's capture: mesh object 62's six lightmapped submeshes"
    );
}
