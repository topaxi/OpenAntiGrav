//! One circuit's road and scenery from a moving camera, drawn by the PSP's GE.
//!
//! Reads `circuit.pack` (`n3ds-packer --psp`) beside `EBOOT.PBP`. It flies the laps of
//! `bench.rs` by itself and shows their figures, also written to `result.txt`; CROSS then
//! flies freely (L: without the view test, SQUARE: without the visibility sets, R: the next
//! way of drawing). A `hold.txt` with a distance along the circuit, then optionally a lap's
//! name, holds the camera there instead, and a `step.txt` sets how far the camera moves a
//! frame in the laps. HOME quits.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

#[macro_use]
extern crate alloc;

mod bench;
#[path = "../../../n3ds/app/src/camera.rs"]
#[allow(dead_code)] // the eye law and the 3DS's screen
mod camera;
mod compact;
mod gu;
mod math;
mod pack_file;

use alloc::{string::String, vec::Vec};

use oag_console_pack as pack;
use psp::sys::{self, CtrlButtons, SceCtrlData};

use bench::How;
use math::F32Ext as _;

psp::module!("oag_circuit", 1, 1);

/// The depth range: the near plane further out than the 3DS's, for a 16-bit depth buffer.
const NEAR: f32 = 4.0;
const FAR: f32 = 4000.0;
const ASPECT: f32 = gu::WIDTH as f32 / gu::HEIGHT as f32;
/// Units the camera moves a frame in free flight, and in a lap of the benchmark.
const SPEED: f32 = 3.0;
const BENCH_STEP: f32 = 8.0;
const SKY: u32 = 0xff70_4830;

struct Free {
    largest: usize,
    total: usize,
}

fn free() -> Free {
    // SAFETY: the two calls read the user partition's free memory.
    unsafe {
        Free {
            largest: sys::sceKernelMaxFreeMemSize(),
            total: sys::sceKernelTotalFreeMemSize(),
        }
    }
}

/// The float unit's control register as the kernel gave it, after which its exceptions are
/// off: with one on, a 0/0 stops the program on the console and not in PPSSPP.
fn mask_float_traps() -> (u32, u32) {
    let (before, after): (u32, u32);
    // SAFETY: reads and writes this thread's floating point control register only.
    unsafe {
        core::arch::asm!(
            ".set push",
            ".set noat",
            "cfc1 {before}, $31",
            "nop",
            "and {after}, {before}, {keep}",
            "ctc1 {after}, $31",
            "nop",
            ".set pop",
            before = out(reg) before,
            after = out(reg) after,
            keep = in(reg) !0x0000_0f80_u32,
        );
    }
    (before, after)
}

fn set_clock(mhz: i32) -> i32 {
    // SAFETY: the two settings the firmware offers games: 222 and 333 MHz.
    unsafe {
        sys::scePowerSetClockFrequency(mhz, mhz, mhz / 2);
        sys::scePowerGetCpuClockFrequency()
    }
}

/// Puts `lines` on the screen and in `result.txt`, and `more` in the file alone.
fn report(lines: &[String], more: &[String]) {
    let mut text = String::new();
    for line in lines {
        psp::dprintln!("{}", line);
    }
    for line in lines.iter().chain(more) {
        text.push_str(line);
        text.push('\n');
    }
    // SAFETY: the path ends in a nul and the handle is closed.
    unsafe {
        let file = sys::sceIoOpen(
            c"result.txt".as_ptr().cast(),
            sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
            0o777,
        );
        if file.0 >= 0 {
            sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
            sys::sceIoClose(file);
        }
    }
}

fn stop(why: &str) -> ! {
    report(&[why.into(), "HOME quits.".into()], &[]);
    loop {
        // SAFETY: waits for the screen's blank.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }
}

fn now() -> u32 {
    // SAFETY: reads the system timer.
    unsafe { sys::sceKernelGetSystemTimeLow() }
}

/// The distance and way of drawing `hold.txt` asks for.
fn held() -> Option<(f32, How)> {
    let file = pack_file::PackFile::read(c"hold.txt")?;
    let mut words = core::str::from_utf8(file.bytes()).ok()?.split_whitespace();
    let distance = words.next()?.parse().ok()?;
    let how = match words.next() {
        Some("2lists") => How::Two,
        Some("compact") => How::Compact,
        Some("split") => How::Split,
        _ => How::Base,
    };
    Some((distance, how))
}

struct Circuit<'a> {
    pack: pack::Pack<'a>,
    memory: Vec<gu::Texture>,
    video: Vec<Option<gu::Texture>>,
    compact: compact::Set,
    split: compact::Set,
}

/// What one frame is drawn with.
#[derive(Clone, Copy)]
struct Setting {
    how: How,
    sets: bool,
    culling: bool,
}

impl Circuit<'_> {
    fn frame(
        &self,
        screen: &mut gu::Gpu,
        path: &camera::Path<'_>,
        distance: f32,
        setting: Setting,
    ) -> bench::Frame {
        let view = path.view(distance);
        let tan_y = (camera::FOV_Y * 0.5).tan();
        let projection =
            glam::camera::rh::proj::opengl::perspective(camera::FOV_Y, ASPECT, NEAR, FAR);
        let in_sight = if setting.sets {
            path.visible(distance)
        } else {
            u64::MAX
        };
        screen.camera(projection.y_axis.y);
        let how = setting.how;
        if how.deferred() {
            screen.begin_deferred(SKY, projection, view);
        } else {
            screen.begin_frame(SKY, projection, view);
        }
        screen.scissor(how == How::NoPixels);
        let compact = match how {
            How::Compact => Some(&self.compact),
            How::Split => Some(&self.split),
            _ => None,
        };
        let (mut draws, mut triangles, mut vertices) = (0, 0, 0);
        let mut state = None;
        let mut bound = None;
        for (i, (draw, geometry)) in self
            .pack
            .draws
            .iter()
            .zip(&self.pack.psp.geometry)
            .enumerate()
        {
            if draw.sections & in_sight == 0
                || (setting.culling
                    && !camera::sees_in(&view, tan_y * ASPECT, tan_y, draw.centre, draw.radius))
            {
                continue;
            }
            let wanted = (draw.material, draw.culled, draw.writes_depth);
            if state != Some(wanted) {
                state = Some(wanted);
                let material = &self.pack.materials[usize::from(draw.material)];
                screen.material(material, draw.culled, draw.writes_depth);
            }
            if bound != Some(draw.texture) {
                bound = Some(draw.texture);
                let at = usize::from(draw.texture);
                let video = self.video.get(at).and_then(Option::as_ref);
                screen.texture(match how {
                    How::NoTexture => None,
                    _ => video.or_else(|| self.memory.get(at)),
                });
            }
            draws += 1;
            if let Some(set) = compact {
                let draw = &set.draws[i];
                screen.draw_compact(set, draw);
                triangles += draw.triangles;
                vertices += draw.index_count as u32;
            } else {
                screen.draw(geometry.vertices, geometry.indices);
                triangles += draw.indices / 3;
                vertices += draw.indices;
            }
        }
        let times = if how.deferred() {
            screen.submit()
        } else {
            screen.end_frame()
        };
        bench::Frame {
            build: times.build,
            wait: times.wait,
            draws,
            triangles,
            vertices,
            list_bytes: times.list_bytes,
        }
    }
}

/// A figure every tenth of the draws, so that a long conversion is not taken for a hang.
fn progress(done: usize, of: usize) {
    let tenth = (of / 10).max(1);
    if done % tenth == 0 && done / tenth < 10 {
        psp::dprint!("{}0% ", done / tenth);
    }
}

/// One lap with vsync, to look at rather than to time, announced first.
fn look(circuit: &Circuit<'_>, screen: &mut gu::Gpu, path: &camera::Path<'_>, step: f32) {
    psp::dprintln!("NEXT: ONE LAP TO LOOK AT (vsync on, compact, 333).");
    psp::dprintln!("The timed laps after it tear; that is expected.");
    for _ in 0..300 {
        // SAFETY: waits for the screen's blank.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }
    screen.restore_display();
    set_clock(333);
    screen.vsync = true;
    let setting = Setting {
        how: How::Compact,
        sets: true,
        culling: true,
    };
    let mut distance = 0.0;
    while distance < path.length() {
        circuit.frame(screen, path, distance, setting);
        distance += step;
    }
    screen.reset_buffers();
    screen.vsync = false;
}

/// The textures most draws use go to video memory first, as far as it holds them.
fn place(pack: &pack::Pack<'_>) -> (Vec<Option<gu::Texture>>, usize, usize) {
    let textures = &pack.psp.textures;
    let mut uses = vec![0_u32; textures.len()];
    for draw in &pack.draws {
        if let Some(count) = uses.get_mut(usize::from(draw.texture)) {
            *count += 1;
        }
    }
    let mut order: Vec<usize> = (0..textures.len()).collect();
    order.sort_by_key(|&i| core::cmp::Reverse(uses[i]));
    // SAFETY: reads the size of video memory.
    let size = unsafe { sys::sceGeEdramGetSize() } as usize;
    let mut at = gu::TEXTURES_AT;
    let mut placed = 0;
    let mut video: Vec<Option<gu::Texture>> = textures.iter().map(|_| None).collect();
    for i in order {
        let bytes = gu::Texture::bytes(&textures[i]);
        if at + bytes <= size {
            // SAFETY: on 16 bytes, inside video memory, after the buffers and the textures
            // placed before.
            video[i] = Some(unsafe { gu::Texture::in_video(&textures[i], at) });
            at += bytes;
            placed += 1;
        }
    }
    (video, placed, at - gu::TEXTURES_AT)
}

/// A number in a file beside the program.
fn number(path: &core::ffi::CStr) -> Option<f32> {
    let file = pack_file::PackFile::read(path)?;
    core::str::from_utf8(file.bytes()).ok()?.trim().parse().ok()
}

fn psp_main() {
    psp::enable_home_button();
    let fcr31 = mask_float_traps();
    let start = free();
    psp::dprintln!("loading circuit.pack...");
    let Some(file) = pack_file::PackFile::read(c"circuit.pack") else {
        stop("no circuit.pack beside EBOOT.PBP");
    };
    let circuit = match pack::read(file.bytes()) {
        Ok(circuit) => circuit,
        Err(error) => stop(&format!("bad pack: {error}")),
    };
    if circuit.psp.geometry.is_empty() {
        stop("the pack has no PSP section");
    }
    let memory = circuit
        .psp
        .textures
        .iter()
        .map(gu::Texture::in_memory)
        .collect();
    let (video, placed, video_bytes) = place(&circuit);
    psp::dprintln!("converting the geometry...");
    let began = now();
    let grid = compact::Grid::new(&circuit.psp.geometry);
    let step_size = grid.step;
    let packed = compact::convert_all(&circuit.psp.geometry, grid, None, progress);
    psp::dprintln!("");
    psp::dprintln!("converting again with long edges split, the slow half...");
    let along: Vec<[f32; 3]> = circuit.path.iter().step_by(8).map(|p| p.position).collect();
    let split = compact::convert_all(&circuit.psp.geometry, grid, Some(&along), progress);
    psp::dprintln!("");
    let converted = now().wrapping_sub(began) / 1000;
    // After the last print: the debug screen leaves the display in its own format.
    let mut screen = gu::Gpu::new();
    screen.flush();
    let loaded = free();
    let textures = circuit.psp.textures.len();
    let texture_bytes: usize = circuit.psp.textures.iter().map(gu::Texture::bytes).sum();
    let largest_list = |frames: &[bench::Frame]| frames.iter().map(|f| f.list_bytes).max();
    let circuit = Circuit {
        pack: circuit,
        memory,
        video,
        compact: packed,
        split,
    };
    let path = camera::Path::new(&circuit.pack.path);
    let length = path.length();

    let held = held();
    let step = number(c"step.txt").unwrap_or(BENCH_STEP).max(1.0);
    if held.is_none() {
        let mut lines = vec![
            format!("OpenAntiGrav circuit, PSP. times in ms: build +wait for the GE"),
            format!(
                "free at start: largest {} total {} B",
                start.largest, start.total
            ),
            format!(
                "free loaded:   largest {} total {} B",
                loaded.largest, loaded.total
            ),
            format!(
                "pack {} B in memory; FCR31 {:08x}, then {:08x}",
                file.bytes().len(),
                fcr31.0,
                fcr31.1
            ),
            format!(
                "vram: buffers {} B, textures {placed}/{textures}, {video_bytes} of {texture_bytes} B",
                gu::TEXTURES_AT
            ),
        ];
        let listed: u32 = circuit.pack.draws.iter().map(|d| d.indices).sum();
        lines.push(format!(
            "converted {converted} ms, grid {step_size}. indices {listed} > {} (split {})",
            circuit.compact.sent(),
            circuit.split.sent()
        ));
        lines.push(format!(
            "triangles {} (split {})",
            circuit.compact.triangles(),
            circuit.split.triangles()
        ));
        look(&circuit, &mut screen, &path, step * 0.5);
        let mut most_list = 0;
        for (mhz, how) in bench::RUNS {
            let mhz = set_clock(mhz);
            let setting = Setting {
                how,
                sets: how != How::NoSets,
                culling: true,
            };
            let mut frames = Vec::with_capacity((length / step) as usize + 1);
            let mut distance = 0.0;
            while distance < length {
                frames.push(circuit.frame(&mut screen, &path, distance, setting));
                if !how.deferred() {
                    screen.show(false);
                }
                distance += step;
            }
            if how.deferred() {
                screen.reset_buffers();
            }
            most_list = most_list.max(largest_list(&frames).unwrap_or(0));
            lines.extend(bench::line(mhz, how, &frames));
        }
        lines.push(format!("largest display list {most_list} B"));
        lines.push("laps above ran without vsync, so they tore.".into());
        lines.push("DONE. CROSS flies, HOME quits.".into());
        let mut per_draw = vec![String::from(
            "per draw: triangles vertices indices_list indices_compact strip split_triangles",
        )];
        for (i, (draw, (c, s))) in circuit
            .pack
            .draws
            .iter()
            .zip(circuit.compact.draws.iter().zip(&circuit.split.draws))
            .enumerate()
        {
            per_draw.push(format!(
                "{i} {} {} {} {} {} {}",
                c.triangles,
                c.unique,
                draw.indices,
                c.index_count,
                u8::from(c.strip),
                s.triangles
            ));
        }
        report(&lines, &per_draw);
        wait_for(CtrlButtons::CROSS);
    }

    set_clock(333);
    screen.vsync = true;
    let mut distance = held.map_or(0.0, |h| h.0);
    let mut setting = Setting {
        how: held.map_or(How::Base, |h| h.1),
        sets: true,
        culling: true,
    };
    let mut before = CtrlButtons::empty();
    loop {
        let now = buttons();
        let pressed = now - before;
        before = now;
        setting.culling ^= pressed.contains(CtrlButtons::LTRIGGER);
        setting.sets ^= pressed.contains(CtrlButtons::SQUARE);
        if pressed.contains(CtrlButtons::RTRIGGER) {
            screen.reset_buffers();
            setting.how = match setting.how {
                How::Base => How::Compact,
                How::Compact => How::Split,
                _ => How::Base,
            };
        }
        circuit.frame(&mut screen, &path, distance, setting);
        if !setting.how.deferred() {
            screen.show(true);
        }
        if held.is_none() {
            distance = (distance + SPEED).rem_euclid(length);
        }
    }
}

fn buttons() -> CtrlButtons {
    let mut data = SceCtrlData::default();
    // SAFETY: one record is asked for and one is given.
    unsafe { sys::sceCtrlPeekBufferPositive(&mut data, 1) };
    data.buttons
}

fn wait_for(button: CtrlButtons) {
    while !buttons().contains(button) {
        // SAFETY: waits for the screen's blank.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }
}
