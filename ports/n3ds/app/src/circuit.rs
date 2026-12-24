//! Stage 3: one circuit's road and scenery from a moving camera, once per eye.
//!
//! Reads `circuit.pack` (`n3ds-packer`). With a `bench` file beside it in the `.3dsx`, first
//! flies the laps of `bench.rs` by itself and shows their figures. A holds the camera, L draws
//! everything without the view test, X without the visibility sets, START quits. Figures go to the lower screen and to
//! `sdmc:/oag-n3ds/circuit.txt`.

use ctru::prelude::*;
use oag_console_pack as pack;

/// What `camera.rs` takes from the simulation's math.
mod math {
    pub use oag_core::math::{Mat4, Vec3, camera};
    pub use std::{vec, vec::Vec};
    /// `std` has the methods `camera.rs` calls.
    pub trait F32Ext {}
}
mod bench;
mod camera;
#[allow(dead_code)] // the overlapped frames are the drive program's
mod gpu;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;

/// Inside the `.3dsx` when it was built with one (`ROMFS` of `build.sh`), else on the card.
const PACKS: [&str; 2] = ["romfs:/circuit.pack", "sdmc:/oag-n3ds/circuit.pack"];
const REPORT: &str = "sdmc:/oag-n3ds/circuit.txt";
/// Units the camera moves a frame.
const SPEED: f32 = 3.0;
const SKY: u32 = 0x3048_70ff;

struct Placed {
    vertex_offset: usize,
    index_offset: usize,
}

#[derive(Default, Clone, Copy)]
struct Seen {
    draws: u32,
    vertices: u32,
    triangles: u32,
}

fn free() -> u32 {
    // SAFETY: reads the linear heap's free bytes.
    unsafe { ctru_sys::linearSpaceFree() }
}

/// Stops with `why` on the lower screen until START.
fn stop(apt: &Apt, hid: &mut Hid, gfx: &Gfx, why: &str) {
    println!("{why}\nPress START to quit.");
    std::fs::write(REPORT, format!("{why}\n")).ok();
    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    machine::set_fast(true);
    let mut report = vec![format!(
        "# model: {} 3DS",
        if machine::is_new() { "New" } else { "old" }
    )];
    report.extend(machine::memory());
    let linear_at_start = free();

    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system, if it has one; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    println!("loading the circuit...");

    let Some(bytes) = PACKS.iter().find_map(|path| std::fs::read(path).ok()) else {
        return stop(
            &apt,
            &mut hid,
            &gfx,
            "No circuit.pack in romfs or in sdmc:/oag-n3ds/",
        );
    };
    let circuit = match pack::read(&bytes) {
        Ok(circuit) => circuit,
        Err(error) => return stop(&apt, &mut hid, &gfx, &format!("Bad pack: {error}")),
    };
    let Some(mut screen) = gpu::Gpu::new(0x20_0000) else {
        return stop(&apt, &mut hid, &gfx, "citro3d did not start");
    };

    let mut textures = Vec::with_capacity(circuit.pica.textures.len());
    for source in &circuit.pica.textures {
        let Some(texture) = gpu::Texture::new(source, false) else {
            return stop(&apt, &mut hid, &gfx, "Out of memory for textures");
        };
        textures.push(texture);
    }
    let linear_after_textures = free();
    // A second copy in video memory, as far as it holds them; the linear one stands in else.
    let mut video: Vec<Option<gpu::Texture>> = circuit
        .pica
        .textures
        .iter()
        .map(|source| gpu::Texture::new(source, true))
        .collect();
    report.push(format!(
        "# textures in VRAM: {} of {}",
        video.iter().flatten().count(),
        video.len()
    ));

    let mut vertex_bytes = Vec::new();
    let mut index_bytes = Vec::new();
    let mut placed = Vec::with_capacity(circuit.draws.len());
    let mut all = Seen::default();
    for (draw, geometry) in circuit.draws.iter().zip(&circuit.pica.geometry) {
        placed.push(Placed {
            vertex_offset: vertex_bytes.len(),
            index_offset: index_bytes.len(),
        });
        vertex_bytes.extend_from_slice(geometry.vertices);
        index_bytes.extend_from_slice(geometry.indices);
        all.draws += 1;
        all.vertices += draw.vertices;
        all.triangles += draw.indices / 3;
    }
    let (Some(vertices), Some(indices)) = (
        gpu::Linear::copy_of(&vertex_bytes),
        gpu::Linear::copy_of(&index_bytes),
    ) else {
        return stop(&apt, &mut hid, &gfx, "Out of memory for geometry");
    };
    let draws = circuit.draws.clone();
    let materials = circuit.materials.clone();
    let points = circuit.path.clone();
    report.push(format!(
        "# pack {} bytes (heap, freed once loaded); vertices {} bytes, indices {} bytes",
        bytes.len(),
        vertex_bytes.len(),
        index_bytes.len()
    ));
    report.push(format!(
        "# linear free: {linear_at_start} at start, {linear_after_textures} after {} textures, {} after geometry",
        textures.len(),
        free()
    ));
    report.extend(machine::memory());
    for line in &report {
        println!("{line}");
    }
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    drop(circuit);
    drop((bytes, vertex_bytes, index_bytes));
    let path = camera::Path::new(&points);

    let mut distance = 0.0_f32;
    // A distance in `hold.txt` puts the camera there and leaves it, for a picture to compare.
    let start: Option<f32> = std::fs::read_to_string("sdmc:/oag-n3ds/hold.txt")
        .ok()
        .and_then(|text| text.trim().parse().ok());
    if let Some(at) = start {
        distance = at;
    }
    let mut held = start.is_some();
    let mut bench = std::fs::read_to_string("romfs:/bench")
        .ok()
        .map(|step| bench::Bench::new(step.trim().parse().unwrap_or(5.0)));
    if bench.is_some() {
        println!("benchmark: four laps, about two minutes");
    }
    let mut in_vram = true;
    let mut three_d = true;
    let mut culling = true;
    let mut sets = true;
    let mut frame = 0_u32;
    let mut window = 0_u32;
    let mut sums = (0.0_f64, 0.0_f64);
    let mut since = std::time::Instant::now();
    while apt.main_loop() {
        hid.scan_input();
        let keys = hid.keys_down();
        if keys.contains(KeyPad::START) {
            break;
        }
        // A window holds one setting only.
        if keys.intersects(KeyPad::A | KeyPad::L | KeyPad::X) {
            (window, sums) = (0, (0.0, 0.0));
            since = std::time::Instant::now();
        }
        held ^= keys.contains(KeyPad::A);
        culling ^= keys.contains(KeyPad::L);
        sets ^= keys.contains(KeyPad::X);

        // SAFETY: reads the slider's position, 0 to 1.
        let mut slider = unsafe { ctru_sys::osGet3DSliderState() };
        let benching = bench.as_ref().and_then(bench::Bench::current);
        if let Some(run) = benching {
            distance = run.distance;
            in_vram = run.vram;
            slider = if run.both { 1.0 } else { 0.0 };
        }
        // One view and the screen in 2D when there is no depth to show.
        let both = slider > 0.0;
        if both != three_d {
            three_d = both;
            // SAFETY: the screens are open (`gfx`).
            unsafe { ctru_sys::gfxSet3D(three_d) };
        }
        let view = path.view(distance);
        let in_sight = if sets {
            path.visible(distance)
        } else {
            u64::MAX
        };
        let visible: Vec<usize> = (0..draws.len())
            .filter(|&i| draws[i].sections & in_sight != 0)
            .filter(|&i| !culling || camera::sees(&view, draws[i].centre, draws[i].radius))
            .collect();
        let mut seen = Seen::default();
        for &i in &visible {
            seen.draws += 1;
            seen.vertices += draws[i].vertices;
            seen.triangles += draws[i].indices / 3;
        }

        screen.begin_frame(benching.is_none());
        let eyes: &[(usize, f32)] = if both {
            &[(0, 1.0), (1, -1.0)]
        } else {
            &[(0, 0.0)]
        };
        for &(eye, side) in eyes {
            screen.eye(eye, SKY, camera::eye_rows(view, side, slider));
            let mut state = None;
            let mut bound = None;
            for &i in &visible {
                let draw = &draws[i];
                let wanted = (draw.material, draw.culled, draw.writes_depth);
                if state != Some(wanted) {
                    state = Some(wanted);
                    let material = &materials[usize::from(draw.material)];
                    screen.material(material, draw.culled, draw.writes_depth);
                }
                if bound != Some(draw.texture) {
                    bound = Some(draw.texture);
                    let at = usize::from(draw.texture);
                    let placed = match video.get_mut(at) {
                        Some(Some(texture)) if in_vram => Some(texture),
                        _ => textures.get_mut(at),
                    };
                    screen.texture(placed);
                }
                screen.draw(
                    &vertices,
                    placed[i].vertex_offset,
                    &indices,
                    placed[i].index_offset,
                    draw.indices,
                    None,
                );
            }
        }
        let (processing, drawing, commands) = screen.end_frame(true);

        if benching.is_some() {
            let bench = bench.as_mut().expect("a run is current");
            if let Some(lines) = bench.frame(processing, drawing, seen.draws, path.length()) {
                println!("\x1b[2J\x1b[H{}", lines.join("\n"));
                report.extend(lines);
                std::fs::write(REPORT, report.join("\n") + "\n").ok();
                held = true;
            }
            continue;
        }
        if bench.is_some() {
            // The figures stay on the lower screen; only the camera moves on.
            if !held {
                distance = (distance + SPEED) % path.length();
            }
            continue;
        }
        sums.0 += f64::from(processing);
        sums.1 += f64::from(drawing);
        frame += 1;
        window += 1;
        if window == 60 {
            window = 0;
            let each = since.elapsed().as_secs_f64() * 1e3 / 60.0;
            since = std::time::Instant::now();
            let (cpu, gpu) = (sums.0 / 60.0, sums.1 / 60.0);
            sums = (0.0, 0.0);
            // SAFETY: reads the VRAM allocator's free bytes; the targets have used it.
            let vram = unsafe { ctru_sys::vramSpaceFree() };
            let screenful = format!(
                "frame {frame}  {each:.1} ms a frame\nCPU {cpu:.1} ms  GPU {gpu:.1} ms\n\
                 draws {}/{}\ntris  {}/{} a view\nverts {}/{}\n\
                 commands {:.0}%  culling {culling}  sets {sets}\nslider {slider:.2}\n\
                 linear free {:.1} MB\nVRAM free {:.2} MB",
                seen.draws,
                all.draws,
                seen.triangles,
                all.triangles,
                seen.vertices,
                all.vertices,
                commands * 100.0,
                f64::from(free()) / 1_048_576.0,
                f64::from(vram) / 1_048_576.0,
            );
            println!("\x1b[2J\x1b[H{screenful}\n\nA holds, L culling, X sets, START quits");
            report.push(screenful.replace('\n', ", "));
            std::fs::write(REPORT, report.join("\n") + "\n").ok();
        }
        if !held {
            distance = (distance + SPEED) % path.length();
        }
    }
}
