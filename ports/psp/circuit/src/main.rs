//! One circuit's road and scenery from a moving camera, drawn by the PSP's GE.
//!
//! Reads `circuit.pack` (`n3ds-packer --psp`) beside `EBOOT.PBP`. It flies the laps of
//! `bench.rs` by itself and shows their figures, also written to `result.txt`; CROSS then
//! flies freely (L: everything without the view test, SQUARE: without the visibility sets).
//! A `hold.txt` with a distance along the circuit holds the camera there instead, and a
//! `step.txt` sets how far the camera moves a frame in the laps. HOME quits.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

#[macro_use]
extern crate alloc;

mod bench;
#[path = "../../../n3ds/app/src/camera.rs"]
#[allow(dead_code)] // the eye law and the 3DS's screen
mod camera;
mod gu;
mod math;
mod pack_file;

use alloc::{string::String, vec::Vec};

use oag_console_pack as pack;
use psp::sys::{self, CtrlButtons, SceCtrlData};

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

/// Puts `lines` on the screen and in `result.txt`.
fn report(lines: &[String]) {
    let mut text = String::new();
    for line in lines {
        psp::dprintln!("{}", line);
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
    report(&[why.into(), "HOME quits.".into()]);
    loop {
        // SAFETY: waits for the screen's blank.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }
}

struct Circuit<'a> {
    pack: pack::Pack<'a>,
    memory: Vec<gu::Texture>,
    video: Vec<Option<gu::Texture>>,
}

/// What one frame is drawn with.
#[derive(Clone, Copy)]
struct Setting {
    sets: bool,
    culling: bool,
    vram: bool,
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
        screen.begin_frame(SKY, projection, view);
        let (mut draws, mut triangles) = (0, 0);
        let mut state = None;
        let mut bound = None;
        for (draw, geometry) in self.pack.draws.iter().zip(&self.pack.psp.geometry) {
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
                screen.texture(if setting.vram {
                    video.or_else(|| self.memory.get(at))
                } else {
                    self.memory.get(at)
                });
            }
            screen.draw(geometry.vertices, geometry.indices);
            draws += 1;
            triangles += draw.indices / 3;
        }
        let times = screen.end_frame();
        bench::Frame {
            build: times.build,
            wait: times.wait,
            draws,
            triangles,
            list_bytes: times.list_bytes,
        }
    }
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
    let mut screen = gu::Gpu::new();
    let memory = circuit
        .psp
        .textures
        .iter()
        .map(gu::Texture::in_memory)
        .collect();
    let (video, placed, video_bytes) = place(&circuit);
    screen.flush();
    let loaded = free();
    let textures = circuit.psp.textures.len();
    let texture_bytes: usize = circuit.psp.textures.iter().map(gu::Texture::bytes).sum();
    let largest_list = |frames: &[bench::Frame]| frames.iter().map(|f| f.list_bytes).max();
    let circuit = Circuit {
        pack: circuit,
        memory,
        video,
    };
    let path = camera::Path::new(&circuit.pack.path);
    let length = path.length();

    let held = number(c"hold.txt");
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
        let mut most_list = 0;
        for run in bench::RUNS {
            let mhz = set_clock(run.mhz);
            let setting = Setting {
                sets: run.sets,
                culling: true,
                vram: run.vram,
            };
            let mut frames = Vec::with_capacity((length / step) as usize + 1);
            let mut distance = 0.0;
            while distance < length {
                frames.push(circuit.frame(&mut screen, &path, distance, setting));
                screen.show(false);
                distance += step;
            }
            most_list = most_list.max(largest_list(&frames).unwrap_or(0));
            lines.extend(bench::line(bench::Run { mhz, ..run }, &frames));
        }
        lines.push(format!("largest display list {most_list} B of 1048576"));
        lines.push("CROSS flies, HOME quits.".into());
        report(&lines);
        wait_for(CtrlButtons::CROSS);
    }

    set_clock(333);
    let mut distance = held.unwrap_or(0.0);
    let mut setting = Setting {
        sets: true,
        culling: true,
        vram: true,
    };
    let mut before = CtrlButtons::empty();
    loop {
        let now = buttons();
        let pressed = now - before;
        before = now;
        setting.culling ^= pressed.contains(CtrlButtons::LTRIGGER);
        setting.sets ^= pressed.contains(CtrlButtons::SQUARE);
        circuit.frame(&mut screen, &path, distance, setting);
        screen.show(true);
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
