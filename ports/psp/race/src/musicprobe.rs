//! `musicprobe` in `quick.txt`: loads the firmware's ATRAC3+ decoder, opens the menu's song and
//! decodes ten seconds of it with nothing sent to the speaker, with the memory left before and
//! after each step and the time of each decode call in `result.txt`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::ffi::c_void;

use psp::sys;

use crate::report::Report;

/// What ten seconds are, at the rate the songs play.
const SAMPLES: usize = 441_000;

/// Decode times in a line of the report.
const ROW: usize = 12;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Line([u8; 64]);

/// `bytes` of zeros on a cache line, for the decoder.
fn aligned(bytes: usize) -> Vec<Line> {
    alloc::vec![Line([0; 64]); bytes.div_ceil(64)]
}

fn memory(report: &mut Report, step: &str) {
    let (largest, total) = crate::free();
    report.say(format!(
        "musicprobe {step}: largest {largest} total {total} B"
    ));
    report.save();
}

/// The probe, if `quick.txt` asks. A failure is written and the game goes on.
#[inline(never)]
pub fn run_if_asked() {
    if !crate::has_word("musicprobe") {
        return;
    }
    // A file of its own: the program's report starts afresh at every start.
    let report = &mut Report::appending(c"result-music.txt");
    memory(report, "start");
    if let Err(why) = probe(report) {
        report.say(format!("musicprobe: no music, {why}"));
    }
    memory(report, "end");
}

fn module(report: &mut Report, module: sys::Module, name: &str) -> Result<(), String> {
    // SAFETY: loads a module of the firmware.
    let code = unsafe { sys::sceUtilityLoadModule(module) };
    memory(report, &format!("after loading {name} ({code:#x})"));
    if code < 0 {
        return Err(format!("{name} module {code:#x}"));
    }
    Ok(())
}

fn probe(report: &mut Report) -> Result<(), String> {
    module(report, sys::Module::AvCodec, "AvCodec")?;
    let loaded = module(report, sys::Module::AvAtrac3Plus, "AvAtrac3Plus").and_then(|()| {
        let decoded = decode(report);
        // SAFETY: unloads what was loaded above, with nothing open.
        unsafe { sys::sceUtilityUnloadModule(sys::Module::AvAtrac3Plus) };
        decoded
    });
    // SAFETY: the same.
    unsafe { sys::sceUtilityUnloadModule(sys::Module::AvCodec) };
    loaded
}

/// The menu's song of the first game on the card `image=` names, as the archive stores it.
fn song(report: &mut Report) -> Result<Vec<u8>, String> {
    let games = crate::iso::games(report).0;
    let game = crate::script::named(&games)
        .or(games.first())
        .ok_or("no game on the card")?;
    let mut disc = oag_source::title::open_source(&game.path, Vec::new(), Vec::new())
        .map_err(|e| format!("{e:#}"))?;
    let name = disc
        .title
        .music
        .and_then(|music| music.front_end)
        .ok_or_else(|| format!("{} names no menu music", disc.title.name))?;
    report.say(format!("musicprobe song: {name} of {}", game.name()));
    disc.archives.read_name(name).map_err(|e| e.to_string())
}

fn decode(report: &mut Report) -> Result<(), String> {
    let data = song(report)?;
    memory(
        report,
        &format!("after reading the song ({} B)", data.len()),
    );
    let mut held = aligned(data.len());
    // SAFETY: the lines hold at least `data.len()` bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(data.as_ptr(), held.as_mut_ptr().cast(), data.len());
    }
    let size = data.len();
    drop(data);
    // SAFETY: `held` outlives the id, which is released below.
    let id = unsafe { sys::sceAtracSetDataAndGetID(held.as_mut_ptr().cast::<c_void>(), size) };
    memory(report, &format!("after opening the song (id {id:#x})"));
    if id < 0 {
        return Err(format!("sceAtracSetDataAndGetID {id:#x}"));
    }
    let decoded = run_decode(report, id);
    // SAFETY: the id opened above.
    unsafe { sys::sceAtracReleaseAtracID(id) };
    decoded
}

fn run_decode(report: &mut Report, id: i32) -> Result<(), String> {
    let mut most = 0_i32;
    // SAFETY: an id that is open.
    let code = unsafe { sys::sceAtracGetMaxSample(id, &mut most) };
    if code < 0 || most <= 0 {
        return Err(format!("sceAtracGetMaxSample {code:#x}"));
    }
    // Two channels of sixteen bits.
    let mut out = aligned(most as usize * 4);
    memory(report, &format!("with a buffer of {most} samples"));
    let mut times = Vec::new();
    let mut samples = 0;
    while samples < SAMPLES {
        let (mut got, mut end, mut remain) = (0_i32, 0_i32, 0_i32);
        let began = crate::now();
        // SAFETY: the buffer holds the most samples a call can give.
        let code = unsafe {
            sys::sceAtracDecodeData(id, out.as_mut_ptr().cast(), &mut got, &mut end, &mut remain)
        };
        let took = crate::now().wrapping_sub(began);
        if code < 0 {
            return Err(format!(
                "sceAtracDecodeData {code:#x} after {samples} samples"
            ));
        }
        times.push(took);
        samples += got.max(0) as usize;
        if end != 0 || got <= 0 {
            break;
        }
    }
    let total: u64 = times.iter().map(|&t| u64::from(t)).sum();
    report.say(format!(
        "musicprobe decoded {samples} samples in {} calls, {total} us in all, {} to {} us a call",
        times.len(),
        times.iter().min().copied().unwrap_or(0),
        times.iter().max().copied().unwrap_or(0),
    ));
    for row in times.chunks(ROW) {
        let row: Vec<String> = row.iter().map(u32::to_string).collect();
        report.say(format!("musicprobe us: {}", row.join(" ")));
    }
    memory(report, "after decoding");
    Ok(())
}
