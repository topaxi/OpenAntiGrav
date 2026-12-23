//! A 2048 `.gxt` texture goes to the GPU with the mip chain its file authors, the file's
//! level count and every level's texels, and no box-filtered level under the last one
//! (`docs/formats/gxt.md`, "Mip chains").
//!
//! **`#[ignore]`d and never run in CI**: needs the extracted 2048 package
//! (`data/extracted/vita/PCSF00007`; `just test-data`).

use std::collections::HashMap;

use crate::lowered::psp2;
use crate::readback;
use oag_mesh::mesh::Texels;
use oag_mesh_render::mesh_render::TextureSinkScope;

const BASE: &str = "data/extracted/vita/PCSF00007/base/PSP2/data.psarc";
const TRACK: &str = "data/art/published/environments/altima/track.rcsmodel";
const NAMED: [&str; 2] = ["track_a_floor_runoff_ds.gxt", "track_a_floor_runoff_n.gxt"];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn altima_uploads_the_levels_each_gxt_authors() {
    let Some(base) = oag_testdata::exact(BASE) else {
        return;
    };
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let mut archive = oag_assets::psarc::Archive::open(&base.display().to_string()).expect("opens");
    let blob = archive.read_path(TRACK).expect("the Altima track");

    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let _sink = TextureSinkScope::open(&device, &queue);
    let (model, _) = psp2::build("altima", &blob, None, &mut |path| {
        let read = archive.read_path(path).ok()?;
        files.insert(path.to_string(), read.clone());
        Some(read)
    })
    .expect("builds");

    let mut chains = 0;
    let mut named = Vec::new();
    let slots = [
        &model.textures,
        &model.lightmaps,
        &model.pad_masks,
        &model.wave_maps,
        &model.fifth_maps,
        &model.sixth_maps,
    ];
    for texture in slots.into_iter().flatten().flatten() {
        let Some(file) = files.get(&texture.label) else {
            continue;
        };
        let Texels::Uploaded { handle, .. } = &texture.texels else {
            panic!("{}: not taken by the sink", texture.label);
        };
        let uploaded = handle
            .get::<wgpu::TextureView>()
            .expect("our own view")
            .texture();
        let parsed = oag_texture::gxt::Gxt::parse(file).expect("parses");
        let authored = parsed.only().expect("one texture");
        if authored.mip_levels < 2 {
            continue;
        }
        chains += 1;
        assert_eq!(
            uploaded.mip_level_count(),
            u32::from(authored.mip_levels),
            "{}: the level count is the file's",
            texture.label
        );
        let name = texture.label.to_ascii_lowercase();
        if let Some(want) = NAMED.iter().find(|n| name.ends_with(*n)) {
            if named.contains(want) {
                continue;
            }
            named.push(want);
            for level in 0..authored.mip_levels {
                let want = authored.level_rgba(file, level).expect("decodes");
                assert_eq!(
                    readback::level(&device, &queue, uploaded, u32::from(level)),
                    want.into_flattened(),
                    "{}: level {level} is the file's",
                    texture.label
                );
            }
        }
    }
    println!("{chains} authored chain(s) bound, named: {named:?}");
    assert_eq!(named.len(), NAMED.len(), "Altima binds {NAMED:?}");
}
