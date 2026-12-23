//! A 2048 `.gxt` texture goes to the GPU with the mip chain its file authors, the file's
//! level count and every level's texels, and no box-filtered level under the last one
//! (`docs/formats/gxt.md`, "Mip chains").
//!
//! **`#[ignore]`d and never run in CI**: needs the extracted 2048 package
//! (`data/extracted/vita/PCSF00007`; `just test-data`).

use std::collections::HashMap;

use crate::lowered::psp2;
use oag_mesh::mesh::Texels;
use oag_mesh_render::mesh_render::TextureSinkScope;

const BASE: &str = "data/extracted/vita/PCSF00007/base/PSP2/data.psarc";
const TRACK: &str = "data/art/published/environments/altima/track.rcsmodel";
const NAMED: [&str; 2] = ["track_a_floor_runoff_ds.gxt", "track_a_floor_runoff_n.gxt"];

/// Level `level` of `texture` read back as tightly packed RGBA8.
fn read_level(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
) -> Vec<u8> {
    let size = texture
        .size()
        .mip_level_size(level, wgpu::TextureDimension::D2);
    let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("level readback"),
        size: u64::from(row * size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            mip_level: level,
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("draining the queue");
    let mapped = buffer.slice(..).get_mapped_range().expect("mapping");
    mapped
        .chunks(row as usize)
        .flat_map(|line| &line[..(size.width * 4) as usize])
        .copied()
        .collect()
}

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
                    read_level(&device, &queue, uploaded, u32::from(level)),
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
