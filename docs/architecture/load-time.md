# Load time: where it goes and what was cut

Where a race load and a boot spend their time, measured on 2026-10-07, and the
five changes that came out of it. Engineering, not reverse engineering: every
number is a wall-clock or `perf` measurement of this build, and every
threshold is **chosen, not measured**.

The headline is that none of it was SIMD. The profile was dominated by work
done more than once: the same entry inflated thousands of times, a path lookup
that scanned and allocated, a texture decoded once per material that names it,
an animation sampled once per vertex, and a 40 MiB disc read decompressed on
one core. Removing repeated work cut the HD race load by a factor of four; no
loop was hot enough, once that was gone, for vector code to pay for itself.

## Results

Release build (`debug = 1`), the development desktop (24 hardware threads,
Linux), `--no-audio`. **This is the headless `--screenshot` path**: process
start to the first race frame written as a PNG
(`--race --screenshot <png> --ticks 1`), or to the boot's first frame
(`--screenshot <png> --ticks 1`). It is not the player's path, which loads on
the `race-load` thread and builds on `race-build` behind a loading screen (see
[Load-to-race transition](race-load-transition.md)); it runs the same
`race::load`, so a cut here is a cut there, but it also pays the capture's own
GPU work and starts the race music on the main thread. Median of three runs;
the load average was 5 to 12 throughout (a desktop in use, no other builds).

### Race load

| Source | Circuit | Before | After | Peak RSS before / after |
| --- | --- | ---: | ---: | ---: |
| Pulse PSP (`pulse-psp-eu.chd`) | `16_Track` | 0.900 s | **0.818 s** | 258 / 286 MiB |
| Pulse PSP | `04_Track` | 0.908 s | **0.820 s** | 259 / 288 MiB |
| Pulse PS2 (`pulse-ps2-eu.chd`) | default | 2.260 s | **1.096 s** | 270 / 311 MiB |
| Pure (`pure-psp-eu.chd`) | default | 0.880 s | **0.777 s** | 275 / 310 MiB |
| HD Fury (`hdfury-ps3-eu-dec.iso`) | Vineta K | 7.940 s | **1.925 s** | 678 / 733 MiB |
| HD PSN (`hd-psn-eu`) | Vineta K | 6.467 s | **1.538 s** | 683 / 754 MiB |
| 2048 (`PCSF00007`) | Altima | 2.945 s | **1.695 s** | 339 / 382 MiB |
| Omega (`data/extracted/ps4`) | Tech De Ra | 4.116 s | **2.111 s** | 988 / 1,032 MiB |

Spread within each triple was under 5% except where a run caught the desktop:
Pulse PS2 before (2.246-2.577 s), 2048's boot before (0.478-0.749 s) and HD
PSN after (1.518-1.737 s).

### Boot to first frame

| Source | First screen | Before | After |
| --- | --- | ---: | ---: |
| Pulse PSP | `LogoFMV` | 0.303 s | 0.324 s |
| Pulse PS2 | `LogoFMV` | 1.323 s | **0.631 s** |
| Pure | `Language Selection` | 0.380 s | 0.421 s |
| HD Fury | `Studio Logo` | 0.274 s | 0.235 s |
| HD PSN | `Studio Logo` | 0.166 s | 0.161 s |
| 2048 | `Boot Studio Logo` | 0.483 s | **0.288 s** |
| Omega | `Language Selection` | 0.721 s | **0.651 s** |

Boot was never the problem: every title but the PS2 reaches its first frame in
well under a second, and the PSP and Pure rows moved by the machine's own
noise (the "after" set ran at a load average of 11; the CHD split's own A/B
below puts the PSP boot cost under its spread). The PS2 row is the CHD split
below; 2048's and Omega's are the PSARC path index.

### On a Steam Deck

The same comparison on an LCD Steam Deck (Zen 2, 8 threads, SteamOS, on AC;
`scaling_governor` `powersave` with EPP `balance_performance`, its defaults),
**with audio on** as a player runs it: two `just appimage-portable` builds,
`main` at 4c8a2372c and this change, each run from `/tmp` against the Deck's
own copies of the discs, interleaved before/after, median of three after one
warm-up pass. All runs exited 0.

| Scenario | Before | After |
| --- | ---: | ---: |
| Race, Pulse PSP `16_Track` | 1.567 s | 1.560 s |
| Race, Pulse PS2 | 3.997 s | **2.291 s** |
| Race, Pure | 1.390 s | 1.367 s |
| Race, HD Fury Vineta K | 15.183 s | **3.476 s** |
| Race, 2048 Altima | 5.665 s | **3.234 s** |
| Race, Omega Tech De Ra | 8.945 s | **4.710 s** |
| Boot, Pulse PS2 | 2.110 s | **1.023 s** |
| Boot, 2048 | 1.016 s | **0.556 s** |

The ratios match the desktop's, a little larger: HD is 4.4x faster on the Deck
against 4.1x here. The Deck's CHD split runs at its 8-thread cap, all of the
APU's threads, and the PS2 rows still halve.

### Proof that nothing changed

- Every one of the 15 screenshots above is **byte-identical** to `main`'s
  (`cmp`), and a second run of the old binary reproduces its own PNG, so the
  comparison can see a difference.
- The headless path opens a `race::TextureSink` (`app/headless.rs`), so those
  frames went through the GPU upload path the player's load uses.
- The race load report (`RUST_LOG=oag_raceplay=debug,oag_game=debug`) is
  line-for-line identical on all eight scenarios plus HD's Talon's Junction,
  except one line: the race scene's texture-upload count on 2048 and Omega
  (2048 `36/582 reused` became `32/217 reused`), because textures shared by
  path now reach the upload cache as one `Arc` - see the texture section.
- `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
  is twelve of twelve clean, every lap time and tick count identical before and
  after. It prints no shield figures, so none are quoted.

## Method

```sh
# a profiling build: frame pointers, because perf's DWARF unwinder returned
# leaf-only stacks for this binary (see "What did not help")
RUSTFLAGS="-C force-frame-pointers=yes" CARGO_TARGET_DIR=target/prof \
    cargo build --release -p oag-game
perf record -F 1999 -g -o hd.data target/prof/release/oag-game \
    data/images/hdfury-ps3-eu-dec.iso --no-audio --race \
    --track /data/environments/01_vineta_k/track.vex --screenshot x.png --ticks 1
perf script -i hd.data | <fold to root;...;leaf stacks>
```

Inclusive time per `oag_*` frame, and the immediate `oag_*` caller of a hot
leaf, located every item below in one pass each. Timings use the plain release
build, never the profiling one.

## What was cut, in order of payoff

### 1. A PSARC path is looked up in a map (`oag_assets::psarc`)

`Archive::index_of_path` scanned the manifest and built a normalised `String`
of every stored path on each lookup, and `Archives::holder_of` asks up to
seven archives per read. That was 14% of HD's load as self time in
`normalise` alone, 24% inclusive. The map is built once at open, keyed by the
same normalisation, first spelling winning a collision as the scan's
`position` did (`two_spellings_of_one_path_resolve_to_the_first_like_a_scan`).
HD Fury 7.94 to 5.49 s, Omega 4.12 to 3.25 s, 2048 2.95 to 2.67 s.

### 2. A race load memoises repeated reads (`oag_assets::read_memo`)

The biggest single item. Every material slot of every model reads its
`.rcsmaterial` once for each pass that inspects it - skin, roles, water, ice,
refraction, light cone, mag wave - and every pad class repeats the lot. On HD
Fury's Vineta K that was **15,194 reads of 758 entries, 3.2 GB inflated for
262 MB of data**; 13,828 of them were reads of 99 materials (5.8 MB). Omega
re-read 2.0 GB of `.gnf`, 2048 0.2 GB of `.rcsmaterial` and `.gxt`.

`Archives::memoising_reads` keeps what `read_name` returns, for entries up to
1 MiB and 64 MiB in all (both chosen, not measured; the largest
`.rcsmaterial` the three race loads read is 0.6 MB). `race::load` asks for it
on the archives it opens and drops them on return, so the memo lives for one
load and never for a session. The report gains one line:

```
archive reads: 14385 of 15194 answered from the read memo (683 entries, 52620 KiB kept)
```

and `race_load_read_memo_ground_truth` fails if the load stops asking for it
(checked by removing the call). HD Fury 5.49 to 2.89 s, HD PSN 6.47 to 2.44 s.
Peak RSS rose 40-50 MiB, the memo itself.

The memo also keeps a neighbour read (`read_preceding`, `read_following`) up to
16 MiB, under the same 64 MiB budget. A Pulse PS2 circuit's texture set is the entry
before its model, and the load asks for it four times (`ps2_texture_set` in
`load/track_inputs.rs`); the trackfile walk of all PS2 circuits asked nine times
per circuit and read 1,091 MiB of disc for 152 MiB of distinct ranges, 46% of its
CPU in LZMA hunk decoding. With the memo the walk is 62-64 s of CPU against
90-114 s (the PS2 walk, now six `..._slice_N` tests, load 20-42).

A hit still copies the bytes, because `oag_mesh::mesh::rcs::Textures` returns
an owned `Vec<u8>`; that copy is about 3% of the remaining HD load. Removing it
means changing that signature at every caller.

### 3. The start gantry's GO edge samples its animation once per frame (`oag_raceplay::gantry::clock`)

`go_edge` searches 361 frames for the board's first green and sampled the
texture-animation table inside the per-vertex texel closure, so every vertex
re-sampled every curve, allocating as it went: a third of HD's load once the
memo was in. The table is now built per frame up front with the same call, so
the edge, settle and exit frames are unchanged (the load report's gantry lines
are identical). HD Fury 2.89 to 1.98 s.

### 4. A 2048 or Omega model decodes each texture file once (`oag_mesh::mesh::rcs::psp2`)

`bind_textures` cached decodes by material, but materials share files:
Altima's track resolves 523 material slots to 164 distinct `.gxt` files, and
decoded all 523. The decode is now keyed by path and shared as one `Arc`;
each material keeps its own slot so a lightmap stays beside its diffuse, and a
`.gnf`'s form is counted per material as before, so the model report is
unchanged. With a texture sink open each file is uploaded once, which is the
one load-report line that moved, and Tech De Ra's control load in
`texture_stream_ground_truth` now holds 200 distinct textures (1.4 GiB)
rather than one per slot. 2048 2.50 to 1.72 s, Omega 3.11 to 2.10 s.
`psp2_texture_dedupe_ground_truth` fails on a per-material cache (checked).

**2048 and Omega: ported** - one builder serves both, so both are measured
above; the path index and the read memo apply to every PSARC title.

### 5. A long CHD read is split across threads (`oag_disc::chd_source`)

The Pulse PS2 disc keeps its music as raw PCM in `54748/PS2MUSIC.WAD`, and a
race reads one track whole: about 40 MiB of LZMA hunks, decompressed one at a
time on the caller's thread, which was over half that race's load and most of
its boot. `ChdSource::read_sectors` now splits a read that gives each worker
4 MiB or more into runs of whole hunks, each read by its own `ChdSource` on the
same file, at most 8 threads (both chosen); smaller reads stay on one thread.

The first threshold was 64 hunks per worker, and an interleaved A/B (five runs
each, the split forced off against on) showed it cost a PSP boot 0.301 to
0.320 s: every worker reopens the file and decodes its hunk map, which a
medium read did not repay. At 4 MiB per worker the same A/B reads: Pulse PSP
boot 0.305 against 0.312 s and Pure 0.407 against 0.410 s (spreads overlap),
Pulse PS2 boot 1.299 to 0.666 s, PS2 race 2.240 to 1.130 s, PSP race 0.904 to
0.890 s. `a_split_chd_read_is_byte_identical_to_a_sector_by_sector_one`
reads 20,011 sectors of the music archive, starting and ending mid-hunk, both
ways. Pulse PS2 race 2.28 to 1.13 s, boot 1.32 to 0.63 s; Pulse PSP race 0.88
to 0.82 s.

`oag-disc` is not in the determinism set, and the bytes are the serial read's
by construction; nothing about the simulation can see the split.

## What did not help

- **Inflating straight into the output buffer.** `psarc::Directory::read_entry`
  inflates each 64 KiB block with `decompress_to_vec_zlib`, which allocates,
  grows by doubling and is then copied into the entry. A fast path through
  `miniz_oxide::inflate::core::decompress` into the entry's own buffer was
  byte-identical over all 11,671 HD and 18,431 2048 entries, and saved **2%**
  (HD 1.98 to 1.94 s). Not kept: the cost is the Huffman decode, not the
  allocation.
- **`zlib-rs` as the inflate backend.** Pure Rust, `Zlib` licence, MSRV 1.75,
  runtime CPU-feature dispatch; byte-identical over the same 30,102 entries.
  Interleaved A/B, five runs each: HD 1.943 to 1.762 s (**-9.3%**), 2048 1.701
  to 1.587 s (**-6.7%**), Omega unchanged (its archives store no deflated
  block). Under the 10% this lane set for a new dependency in a determinism
  crate, so not taken then. Taken later, see "Inflate unified on `flate2`"
  in `docs/architecture/workspace-layout.md`, which measured it again with the
  whole `Archive::read` path (including the Fury disc this entry used) and
  found a larger gain: HD Fury 9.2 to 10.5 s down to 6.7 s.
- **`perf record --call-graph dwarf`.** Every stack came back as its leaf
  frame alone on this binary, which made the first profile read as "inflate
  is 30%" with no caller. Use a frame-pointer build.
- **SIMD.** Nothing left in the profile is a tight loop over plain arrays that
  autovectorisation has missed: what remains is entropy decoding (inflate,
  PVRTC, MP3, ATRAC9) and tiling arithmetic with data-dependent addressing.

## Where the rest goes

After the five changes, on the headless path:

| Title | Main thread, by phase |
| --- | --- |
| HD Fury | `race::load` 53% (pads 17%, track model 14%, audio banks 6%), the screenshot capture 17%, race music 14% |
| 2048 | `race::load` 54% (track model 28%: PVRTC decode, `.gxt` twiddle, collision raycasts), capture 29%, race music 9% |
| Omega | `race::load` 27% (track model 12%: GNF untile and BC7), plus ATRAC9 music decode on ten threads |
| Pulse PS2 | race music 58%, before the CHD split; `race::load` 21% |

These shares are the 2026-10-07 figures; the stage log's own, and what the seventh round moved,
are under "Seventh round".

Inflate of distinct data is still 42% of HD's samples and 36% of 2048's.
HD's race music start used to inflate all fifteen MP3 tracks whole to measure
their lengths (`oag_music::measure`). It reads each track's first PSARC block
since 2026-10-19 (`psarc::Archive::peek`): 305 ms became 23 ms on the Steam
Deck, on the `race-music` thread ([music threads](music-threads.md)).

## `memchr` and `CharSearcher` in a debug build

A headless HD Fury race load (`--race --screenshot <png> --ticks 1`,
`hdfury-ps3-eu-dec.iso`, default circuit, `target/debug/oag-game` built with
`-Cforce-frame-pointers=yes`) spent 22.5% of its CPU samples in
`core::slice::memchr::memchr_aligned` (15.3%) and `CharSearcher::next_match`
(7.2%). Every one of those samples is under
`naga::span::Span::location` called from `naga::back::spv::BlockContext::write_block`
(1,051 of 1,051): naga's SPIR-V writer resolves a line and column for each
statement by rescanning the shader source, when wgpu's `InstanceFlags::DEBUG`
is set. `InstanceFlags::from_build_config` sets it in a debug build only, so
the release build never paid it (0.18% of samples there). It is not string
scanning in `oag-tables` or `oag-ui`.

`oag_game::adapter::instance` now removes `DEBUG` and keeps `VALIDATION`.
Same load, three interleaved runs each, `perf stat -e instructions:u`, load
average 3.5 to 3.6:

| | before | after |
| --- | ---: | ---: |
| instructions:u | 82.18 / 82.19 / 82.20 G | 44.24 / 44.17 / 44.18 G (**-46%**) |
| user time | 4.72 / 4.68 / 4.73 s | 2.96 / 3.00 / 2.97 s (**-37%**) |
| `memchr_aligned` + `CharSearcher` | 22.5% of samples | 0.07% |

The captured PNG is byte-identical in all six runs. The cost left is inflate
(17% of samples), music decode and the shader pipeline itself. The release
build is untouched by the change.

**To get the labels back:** `OAG_WGPU_DEBUG=1` keeps `InstanceFlags::DEBUG` in any build (`oag_game::adapter::DEBUG_LABELS_VAR`), for RenderDoc or a validation message read by label. It costs the load the quarter above and changes no picture.

**To try a smaller device:** `OAG_MAX_TEXTURE_SIDE=<n>` makes the device with `max_texture_dimension_2d` at most `n` (`oag_mesh::mesh_render::required_limits`), so a Steam Deck's 16,384 or a phone's 8,192 is a desktop run away. Unset changes nothing.

## The player's path, and per-frame CPU

One `--measure-race-load 1` on HD Fury in an Xvfb display with lavapipe
(software Vulkan), the old binary against the new: the loading stage drew 615
frames before and 329 after, and `race-build`'s `build_race_stage` was 1,284
and 1,266 ms - unchanged, as it should be, since nothing above touched the
scene build. Under lavapipe every race frame misses 16.7 ms, so no frame time
from that run means anything; **the player's path was not measured on a
presenting GPU.**

A `perf` profile of the same run, kept to `oag_*` frames, puts the whole race
frame (`Scene::render`, `RaceStage::draw_hud`, `Race::tick`, the particle
stage) at well under 1% of samples against the software rasteriser's threads.
**No per-frame CPU hot spot was found in this build's own code**, and none was
optimised; a presenting-GPU profile is the open step.

## A scripted launch: what a `--drive` test pays

The tests of the `gpu-vram` group (`docs/architecture/gate-wall-time.md`) are
mostly one `oag-game --drive` launch each, and a launch is where their seconds
go. Measured 2026-11-24 on the development desktop (AMD, 24 hardware threads),
debug test profile (our crates and dependencies at opt-level 2), Pulse PSP EU,
`--no-audio --no-intro`, a fresh profile per launch, the load average between
17 and 60 (other lanes' gates ran throughout). **User CPU is the number to
read**: wall clock moves with the load, and the instruction count of a launch
(`perf stat -e instructions:u`) moved less than 1% between repeats.

| Launch (script ends at) | Wall before | Wall after | User s before | User s after |
| --- | ---: | ---: | ---: | ---: |
| `boot; ticks 1` (first frame) | 0.83 s | 0.59 s | 1.45 s | 0.80 s |
| Main menu | 0.95 s | 0.76 s | 1.70 s | 0.76 s |
| RACE CAMPAIGN open, `ticks 10` | 1.81 s | 1.30 s | 1.99 s | 1.00 s |
| Race, first tick | 2.55 s | 3.15 s | 3.53 s | 2.82 s |
| Race, 400 ticks | 4.39 s | 3.70 s | 4.25 s | 2.86 s |
| Race walk of the pause test (menu, race, pause, GAME OPTIONS, 2 presses) | 4.44 s | 4.08 s | 4.37 s | 2.91 s |

(Medians of three. The race row's wall clocks are not ordered at this load, a
run can wait for a core; their user seconds are.) User instructions, `perf stat -e instructions:u`, interleaved before and after
(both changes below), with the peak RSS of the process (`/usr/bin/time -f %M`,
median of three):

| Launch | Before | After | Peak RSS before / after |
| --- | ---: | ---: | ---: |
| Pulse PSP, menu walk (RACE CAMPAIGN open) | 21.05 G | 9.4 G | 200 / 208 MiB |
| Pulse PSP, race to 400 ticks, pause, GAME OPTIONS, two presses | 43.6 G | 26.7 G | 307 / 316 MiB |
| Pulse PS2, the same race walk | 80.5 G | 62.7 G | 457 / 470 MiB |

The pool costs 8 to 13 MiB of idle handles (a decoded hunk map each; measured with up to twelve kept per path, now sixteen in all).

Where a launch's CPU went before (`perf record -e cpu-clock:u --call-graph fp`
on the frame-pointer build, share of the launch's samples; the shares of
threads add up, the process has about fifteen):

- **`Chd::open`: 25 %** of a PSP launch, 148 calls in one run (`circuit-lengths`
  36, the main thread 14 on the Pulse PSP disc alone, the rest on the music and
  source threads reading the other discs in `data/images/`). Each decodes the
  whole hunk map, a Huffman walk and a CRC-16 per hunk: 8 to 14 ms of CPU for a
  200 MB PSP image, 10 to 14 ms for the 3.7 GB PS2 one.
- **PSARC path digests: 22 %** of a menu-only launch. The soundtrack survey
  and the source list identify every 2048, HD and Omega archive on the disk,
  and each `match_paths_to_entries` hashes every manifest path (tens of
  thousands per archive).
- **Pipeline compile in `race-build`: 31 to 35 %** of a launch that races
  (`create_render_pipeline` -> naga `process_overrides` and SPIR-V writing, 20
  % and 10 %). Untouched: the scene already shares modules and pipelines
  across its drawables (`oag_mesh::mesh_render::pipeline_cache`), so what is
  left is naga's cost per distinct override set.
- **PS2 music, 36 % of a PS2 launch**: the menu and race songs are LZMA hunks
  of the CHD, decoded on `menu-music` and `race-music` also under `--no-audio`,
  whose null mixer keeps the song selection (the marquee) identical to a real
  run. Untouched.
- Boot to the first frame is 0.8 s wall here against the 0.3 s above because
  a launch now also surveys every image in `data/images/`; the first frame
  itself is not what it waits for.

### Idle CHD handles are reused (`oag_disc::chd_source`)

A dropped `ChdSource` hands its opened handle (the decoded map, its buffers and
the hunk it last read) to a pool; the next `ChdSource::open` of the same file
takes one back instead of decoding the map again. "The same file" is read from
the open handle, never from the path before the open: on Unix its device, inode,
size, modification and change times (two spellings of one image share a handle,
a file replaced under its path does not), elsewhere its resolved path, size and
modification time. A handle belongs to one source at a time, so no two threads
share a read position; sixteen are kept in all, the one returned longest ago
dropped first (`chd_source/pool.rs`); the web build, which opens a registered
blob, does not pool. Bytes are the same: `a_reopened_chd_reads_the_bytes_a_new_handle_does`
and the split-read test pass, as do the disc crate's 100 tests. Menu launch
21.05 G -> 10.6 G user instructions, race walk 43.6 G -> 27.8 G (the pool alone).

### PSARC path digests (`oag_formats::psarc`)

`md5::digest` copied the message to pad it and picked each step's mixing
function inside a 64 step loop; `path_digest` allocated the uppercased path.
Now the tail is padded on the stack, each round is its own loop, and an ASCII
path uppercases into a stack buffer. The digests are the same (RFC 1321 and
`hashlib` vectors at the block boundaries, every entry of every real archive in
`psarc_ground_truth`): 600,000 path digests 3.56 G -> 1.22 G user instructions
(release build), a menu launch 10.6 G -> 9.4 G.

### A whole module

`campaign_cursor_ground_truth` (33 launching tests) alone with nextest at its
cap of 4, six interleaved before/after pairs, load 17 to 42:

| | Before (median, range) | After |
| --- | ---: | ---: |
| User CPU of the run | 243 s (224 to 283) | 171 s (155 to 206) |
| Wall clock of the run | 37.3 s (34.6 to 57.5) | 32.4 s (29.2 to 54.6) |
| Summed test seconds | 127 s (117 to 206) | 107 s (94 to 194) |

The wall clock gains less than the CPU because at the cap of 4 a module is
bound by its longest tests as well; in the gate, with the cores shared by the
other 17 tests of a slice, CPU is the larger part of a launch's seconds
(the module summed 210 s there against 116 s alone).

### Third round (2026-11-24): archive manifests, pipelines, MENU BACK launches

Same machine and method (frame-pointer release build, `perf stat -e instructions:u`
and `perf record -e cpu-clock:u --call-graph fp`), before and after interleaved,
load 29 to 66 throughout (other lanes' gates); the instruction counts repeated to
under 1 % between runs of one binary on the menu launch.

**A PSARC archive's parsed manifest is shared by every open of the same bytes**
(`oag_assets::psarc::Archive::from_source`, `psarc/parsed.rs`). A Pulse launch
opens each 2048, HD and Omega archive on the disk three to five times (the
soundtrack scan, the title's source, the launcher's survey: 153 opens of about
45 archives, 110 ms of `match_paths_to_entries` alone), and each open inflated
the manifest, MD5-hashed every path and built the path index. The parse is kept by
the content of the table of contents and the stored manifest (lengths and two
64-bit digests), 128 archives, oldest out first; a second opener waits for the
first on the archive's own lock. The reads are unchanged (the same ranges are
read and recorded), only what is derived from them is not repeated.

| Launch (Pulse PSP, release build) | Before | After | Peak RSS before / after |
| --- | ---: | ---: | ---: |
| Menu to RACE page, `ticks 30` | 4.85 G (4.34 to 4.85) | 3.24 G (3.24 to 3.25), -33 % | 194 / 223 MiB |
| Race, 400 ticks | 20.5 G (20.49 to 20.52) | 18.9 G (18.88 to 18.89), -8 % | 319 / 332 MiB |

(Instructions: median and range of eight, then five interleaved pairs; the menu
launch's before side has an occasional run that is cut short at 4.34 G, the after
side none. RSS: median of three, `/usr/bin/time -f %M`, the before side's range
179 to 224 and 309 to 330 MB overlapping the after side's; the shelf keeps every
surveyed archive's paths and index for the life of the process, about 10 to 30 MB.)

**The race build's pipeline compile, measured and left alone.** 158 distinct
pipelines are built for a Pulse PSP race (the scope's cache already turns about
9,800 requests into them), 1.0 s of wall clock on the `race-build` thread at load
40: `fs_main_blend` 66 (0.44 s), `fs_main_alpha_test_velocity` 28, `fs_main_velocity`
19, `fs_main_stamp_velocity` 16, `fs_main_blend_velocity` 16, the rest 13. `race-build`
is 42 to 45 % of a racing launch's CPU, 35 % of it `compile_stage` (naga's
`process_overrides` 21 %, of which `revalidate` 9 % and the module clone 5 %, then the
SPIR-V write 12 %); the driver's own compile is under 1 % because RADV links
lazily.

- **A disk pipeline cache cannot pay, so it is not built.** The one `unsafe`
  wgpu call it needs (`Device::create_pipeline_cache`,
  `docs/architecture/dependency-upgrades.md`, the `PipelineCache` bullet) is
  allowed only if the benefit is big. It is not, for two reasons.
  - The cache goes to `vkCreateGraphicsPipelines` only (`wgpu-hal` 30.0.1
    `vulkan/device.rs`, `create_render_pipeline`), after `compile_stage` has run
    naga's override processing, validation and SPIR-V write, so the 35 % above is
    paid with or without it.
  - What it skips is the driver's compile, and mesa's own shader disk cache
    (`~/.cache/mesa_shader_cache`, no code of ours) already skips that on a second
    launch. Pulse PSP race launch, 400 ticks, `target/debug`, `perf stat -e
    instructions:u`, three pairs at load 62 to 64: a fresh empty
    `MESA_SHADER_CACHE_DIR` 65.5 / 65.9 / 65.9 G, the warmed one 24.0 / 24.1 /
    23.8 G (-63 %). That is the whole cold-to-warm saving a pipeline cache could
    offer, and the player and the gate already have it. What a pipeline cache adds
    on top is the warm driver's own share: `perf record -e instructions:u -c
    5000000` puts `libvulkan_radeon.so` at 0.50 % of the warm launch's 24.0 G
    (`oag-game` 90.3 %, `libc` 8.7 %); `cpu-clock:u` sampling gave 1.97 % and
    0.97 % in two runs. Ceiling: about 1 %, against the 10 % bar. RADV only;
    NVIDIA's driver cache was not measured here.
- **One module per stage did not pay.** `mesh.wesl` as a 10 KB vertex module
  (no entry point but `vs_main`, two overrides) and a 90 KB fragment module cut
  `process_overrides` on the vertex stage to a clone of 10 KB: 18.9 -> 18.5 G on
  a race launch (1.5 to 2 %, six interleaved pairs at load 15 to 62), because the
  fragment stage is where naga's time goes. Dropped, not committed.
- **Not tried, with its estimate.** 32 of the 158 are the unblended pair of every
  distinct override set (`unblended_pipeline`, and the plain circuit's), selected
  only by a transparent draw of `BlendClass::None`; not building it where no draw selects it is about 7 % of a racing launch and
  needs a rule for a model whose draws change after the build
  (`Model::transparent_draws` is pushed to by `oag-livery` before it, never after).
  The additive pair is also drawn by `Drawable::draw_additive` and the alpha-over
  pair by the absorb overlay and the track shine, so those are not candidates.
  Building lazily on first draw would put the compile on the frame thread. (Done in the fourth round,
  by what the draws can pick rather than by lazy builds.)

**A launch per MENU BACK choice became one.** The drive's new `config <setting>=<value>`
step applies a setting as a changed menu row does, from any screen
(`docs/tools/oag-game.md`). `campaign_cursor_ground_truth`'s
`leaves_on_the_resolved_button` and `help_opens_on_the_displaced_button` (14 tests)
and four tests of `footer_hint_ground_truth` run the three choices in one launch,
every `expect` kept, going back onto the screen with the last forward steps of its
path. Whole modules at the gate's profile (`target/debug`, nextest, user instructions
of the `cargo nextest run`, two interleaved rounds, load 50 to 80):

| Module | Before | After |
| --- | ---: | ---: |
| `campaign_cursor_ground_truth` (33 tests) | 1,753 G, 1,755 G; 60.5 s, 70.3 s wall | 1,141 G, 1,159 G; 42.1 s, 42.1 s wall (-35 % instructions) |
| `footer_hint_ground_truth` (14 tests) | 671 G, 677 G | 545 G, 552 G (-19 %) |

**The last per-choice launches (2026-11-28).** The footer-hint tests for Cell
Selection, photo mode and Pure's race page now launch once. Cell Selection reads the
campaign cursor, so its script puts the cursor back and `expect`s it before leaving;
photo mode switches the choice inside one race. The Pulse PS2 photo-and-viewer pair
(`..._under_original`, `..._under_circle`) became one test,
`pulse_ps2_photo_mode_and_viewer_leave_on_the_resolved_button`: one race launch and
one viewer launch for both choices, the viewer booting on the choice the race saved
last (so that one is still read from `settings.toml`; photo mode now reaches `circle`
only through `config`, and `boots_under_menu_back` covers the boot read). Both builds
of the test binary run directly, six interleaved pairs, `--test-threads=4`, load 4 to
20 (24 threads), medians; summed is the per-test seconds of `--report-time`, what the
`gpu-vram` group adds up:

| Module | User CPU | Wall | Summed |
| --- | ---: | ---: | ---: |
| `footer_hint_ground_truth` (14 tests) | 23.4 -> 20.5 s (-12 %) | 6.66 -> 6.72 s | 21.9 -> 19.3 s |
| `campaign_cursor_ground_truth` (37 -> 36 tests) | 52.4 -> 48.9 s (-7 %) | 21.2 -> 20.5 s | 61.2 -> 57.9 s |

Per test: Cell Selection 1.24 -> 0.70 s, photo-mode hints 4.23 -> 2.18 s, Pure race
page 0.59 -> 0.31 s, the PS2 photo-and-viewer pair 8.37 -> 5.36 s. Together that is
about 6 s of a group that summed to 1,788 s in the selection `gate-wall-time.md`
measured: no gate hold moves visibly. Neither module's wall clock moves much, its
slowest tests being elsewhere.

```sh
cargo test -p oag-game --test it_a_g --no-run   # keep a copy of the binary before the edit
OAG_REQUIRE_GAME_DATA=1 RUSTC_BOOTSTRAP=1 /usr/bin/time -f '%U %e' <it_a_g> \
  --ignored footer_hint_ground_truth:: --test-threads=4 -Z unstable-options --report-time
```

**PS2 music under `--no-audio`, read and not changed.** The 36 % of a PS2 launch
is the CHD's LZMA hunks of `PS2MUSIC.WAD`, read to build a `Sound` whose length
the null mixer still advances a song by (the marquee shows each race song once).
Skipping the read means a length-only `Sound` from the WAD's index, an audio
change, not a quiet one.

### Fourth round (2026-11-24): a model builds only the pipelines its draws can pick

**What a race binds against what it builds.** Pulse PSP race, 400 ticks and again 3,000
ticks of autopilot (`oag_mesh::mesh_render::pipeline_cache`'s scope, a counter at each
`create_render_pipeline` miss and a set of every pipeline passed to `set_pipeline`; the
instrumentation was not kept): **158 distinct pipelines created, 31 bound**, the same 31 at
both lengths. The rest are not drawn in a race that fires no weapon, absorbs nothing and
wrecks nothing, but a weapon, a shield or a wreck can bind them at any time, so none of
them is built lazily: a first-use compile on the frame thread is a hitch in play. What can
be dropped with no hitch is a pipeline **no draw of the model can pick**, which is known at
build because a built `Model` is immutable (`Drawable` holds it in an `Arc`).

Where the 158 came from (`mesh_render::build_with`, per model, before): the alpha-over,
additive and unblended pairs (two-sided and culled twin of each), a pair per authored
blend state, the glow stamp's two pairs, the plain-draw copies of all of those on a
circuit, and the model-level cutout pipeline, for every model whatever its draws name. A
plasma halo of two blended draws built 6 blended pipelines, a hull with one transparent
draw built 6 blended and 4 stamp pipelines, and a model with no cutout draw a cutout
pipeline.

**The change** (`mesh_render/reach.rs`): `build` asks which pipelines its draws can pick and
builds those.

- The pick is one rule, `blend::Pick::of`, read by `TransparentPipelines::select` and by
  the build (`Stamp::is_additive` likewise for the stamp), so what is built and what is
  drawn cannot drift apart. A draw's twin is its own `culled`.
- The overlay and shine passes index the alpha-over (absorb overlay, track shine) or
  additive (`draw_additive`) pair by any draw's `culled`, whatever its list, so those two
  pairs are built for the twins of every list; the unblended pair, each authored pair and
  the stamp pairs only for the transparent draws that select them (a circuit's plain draws
  select the plain set, the rest the model-wide one).
- A twin no draw picks holds the other twin's pipeline; a pair none picks holds the
  alpha-over pair's two-sided pipeline (the stamp's additive pair, the stamp's alpha-over
  one). The cutout pipeline a draw with no reference picks is built only where a cutout draw
  names none; a model with no transparent draw has no stamp pairs.
- The viewer, the capture and the race draw each `Built` with the model it was built from;
  every writer of a model's draws (`oag-livery`, `flyer::clip`, the weapon loader's
  `cull_as_authored`) runs before `build`.

| Pulse PSP, 400 ticks | Before | After |
| --- | ---: | ---: |
| Pipelines created (mesh scope, which is about 97 % of the launch's `create_render_pipeline`: `oag-post`, `oag-fx` and `oag-render` together are about 1 %) | 158 | 104 |
| Race launch, warm Mesa cache, `perf stat -e instructions:u` (`target/debug`), four interleaved pairs, load 35 to 41 | 24.12, 24.12, 24.22, 24.12 G | 21.13, 21.13, 21.13, 21.11 G (-12.4 %) |
| Headless race load to first frame (`--race --screenshot --ticks 1`), five interleaved pairs, load 30 to 34 | 1.10 to 1.23 s | 0.89 to 0.94 s |
| `photo_mode_ground_truth` (14 tests, whole races), `cargo nextest run`, two interleaved rounds, load 74 to 97 | 1,036.7 G, 1,025.0 G | 939.5 G, 931.5 G (-9.4 %, -9.1 %) |

Nothing moved onto the frame thread: the pipelines are built where they were, at load.
Pixels: the PNG's decoded scanlines are identical, base against new, for Pulse PSP
(400 ticks held cross, 1,500 and 4,000 ticks autopilot), Pulse PS2, Pure PSP, Pulse PSP
USA, HD/Fury (PS3) and Omega (600 ticks autopilot); the files differ only in the embedded
command-line metadata (their own output path). None of those frames draws a weapon
halo, a wreck or the absorb overlay, so the claim for them rests on
`reach::tests::every_transparent_draw_selects_a_pipeline_built_for_it` (a model mixing all
four classes and both cull modes picks a different pipeline for each draw), the shared
rule above, and the frame tests of the gate.

**Measured and left.** After the change a launch's `create_render_pipeline` is still
about 29 % of its samples, 27 to 28 % of it the mesh scope. The largest piece left is
`foliage::pipelines` (4 pipelines, 4 % of samples): they are drawn only under
`graphics.scenery_sort = depth`, but that setting is applied every frame and changes in
the pause menu, so a race that starts on `original` still needs them the moment it
changes. Dropping them needs a rebuild on the change. Under the same constraint the
masked (`Velocity::Gated`) and culled solid sets, the circuit's four cutout-reference sets
and a role for each overlay build (the absorb overlay never draws additive; a shine pass
only alpha-over) would cut more.

### Fifth round (2026-11-24): build-time SPIR-V cannot reach the mesh pipelines

**Question.** naga runs twice per race launch: `create_shader_module` parses and validates
the WGSL, and `wgpu-hal`'s Vulkan `compile_stage` (inside every `create_render_pipeline`)
processes the override constants, revalidates and writes SPIR-V. Would SPIR-V that naga
writes at build time, handed over with `Device::create_shader_module_passthrough`, remove
enough of that (a stop bar of about 10 % of the launch)?

**Split** (Pulse PSP race, 400 ticks, warm Mesa cache, `target/debug` built with
`-Cforce-frame-pointers=yes`; `perf record -e instructions:u -c 5000000 --user-callchains
--call-graph fp`, two runs, load 70 to 73; children percentages):

| Where | Run 1 | Run 2 |
| --- | ---: | ---: |
| `compile_stage` (all of `create_render_pipeline` but 0.1 %) | 25.46 % | 25.36 % |
| of it `process_overrides` (override substitution, compaction, `revalidate`) | 15.43 % | 15.43 % |
| of it `spv::write_vec` | 9.35 % | 9.30 % |
| `create_shader_module` (WGSL parse and validate) | 5.47 % | 5.59 % |
| Launch total, `perf stat -e instructions:u`, three runs (the frame-pointer build, hence above the Fourth round's 21.13 G) | 21.82, 21.82, 21.82 G | |

By caller (run 1, stacks walked up to the first `oag_` frame): `compile_stage` 25.0 % from
the mesh scope (`mesh_render::build_with`, `foliage`, `stamp`, `prepass`) and 0.5 % from
everything else; `create_shader_module` 4.3 % mesh and 1.1 % everything else. An earlier
`cpu-clock:u` record (load 24) gave the same shape: 29.0 % compile, 28.6 of it mesh.

**Why the mesh share is out of reach.** Every mesh pipeline carries override constants
that only exist at run time: `slots_present` and `emissive_rows` from the model's
textures on every pipeline, `alpha_test_ref` from a model's materials, the six `flame_*`
numbers off the disc, `material_lod_bias` from the title, `aniso_max` from the player's
setting, and about twenty 0/1 flags decided by the model (`mesh_render::build_with`,
`texlod::constants`). The build has no disc, and naga 30's SPIR-V writer cannot emit
specialization constants (`back/spv/block.rs:724` and `writer.rs:2772` return
`Error::Override`), so there is no build-time blob to hand over for any mesh stage. What
build-time SPIR-V can reach is the non-mesh 1.6 % (0.5 + 1.1), about 0.35 G per race
launch, a fixed amount whatever the test does after. The cheapest race launch a module can
make, `--race --screenshot --ticks 1` (same build and cache, three runs, load 47), is 11.94,
11.94, 11.94 G, so no race-spawning module can save more than about 2.9 %. Below the bar:
nothing was built.

**Traps recorded for any later passthrough work** (`wgpu-hal` 30.0.2, `wgpu-core` 30.0.2):

- Constants are silently dropped. `wgpu-core` passes each stage's `constants` down
  (`device/resource.rs:4681`, `:4826`), and `compile_stage`'s `ShaderModule::Raw` branch
  (`vulkan/device.rs:706-707`) never reads them. A passthrough module with overrides draws
  with the defaults and reports nothing. Its interface is not validated either
  (`validation.rs:325`, `ShaderMetaData::Passthrough` has none).
- Bindings are renumbered per layout. Every bind group layout entry gets a dense Vulkan
  binding by its position (`vulkan/device.rs` around 1416 to 1455), and the pipeline
  layout hands that map to naga (around 1611 to 1630). A blob must carry the same numbers
  and binding-array sizes as the layout it is used with.
- The writer options depend on the device: SPIR-V version from the device's API version,
  `Unchecked` against `Restrict` bounds checks from robust buffer and image access,
  `LABEL_VARYINGS` off on Qualcomm, `DEBUG` from the instance flags (`vulkan/adapter.rs`
  around 2774 to 2870). These live in a private field (`naga_options`).
- `SEPARATE_ENTRY_POINTS` is set on every Vulkan device (`vulkan/adapter.rs:2299`), so
  every module stays naga IR and is compiled again for each pipeline, entry point by
  entry point.

**Repeated work, measured.** A throwaway line at the mesh scope cache's miss (not kept)
counted the stages the race compiles: 101 pipelines, 202 stages, **64 distinct**
(module, entry point, constants) keys (22 vertex, 42 fragment), all on the two mesh
modules. Blended twins and the plain-draw copies differ in blend, cull or depth state only,
so two thirds of the stage compiles write SPIR-V that an earlier pipeline already wrote.

**Designs left to the maintainer** (both break the approved invariant, "the blob is
naga's build-time output", so neither was built):

1. Memoise in process: write each distinct stage once with naga at run time and hand it to
   later pipelines through passthrough. Ceiling about 2/3 of the mesh `compile_stage`, so
   about 17 % of the launch, on the first launch and every later one. Needs the device's
   writer options mirrored by hand (above) and a guard against the binding renumbering.
2. A SPIR-V disk cache keyed on naga's version, the shader text, entry point, constants,
   layout and the device's writer options. Ceiling all of naga, about 31 % (25.4 + 5.5),
   on a warm launch. A cache read from disk is input the driver trusts, so it needs the
   recovery a passthrough path would need anyway.

3. Unmeasured, and with no `unsafe`: resolve the overrides once per distinct key with
   `naga::back::pipeline_constants::process_overrides` and hand `wgpu` the resulting IR
   (`ShaderSource::Naga`, behind `wgpu`'s `naga-ir` feature). A module with one entry point
   and no overrides skips the compaction and revalidation (`pipeline_constants.rs` around
   line 93), but `wgpu-core` still validates each module and the SPIR-V write still runs per
   pipeline, so the gain is some part of `process_overrides`' 15.4 %. Measured in the Sixth
   round: 6.2 % of a race walk, 8.6 % of a bare race launch.

Neither of the first two has a device-lost fallback to lean on: the native build registers no device-lost
callback (only the web build does, `oag-game`'s `app/gpu.rs`).

Reproducing: build `oag-game` with `RUSTFLAGS=-Cforce-frame-pointers=yes` into a separate
`CARGO_TARGET_DIR`, prime `MESA_SHADER_CACHE_DIR` with one run, then run the Pulse PSP
`--drive` walk of the Fourth round (`boot; select racebox; ...; until stage=race within
4000; ticks 400;`, `--seed 7 --no-audio --no-intro`, headless, `OAG_MODS` and `XDG_*` on a
scratch profile) under `perf stat -e instructions:u` and the `perf record` above; split with
`perf report --children --no-inline --sort sym`.

### Sixth round (2026-11-24): resolving the overrides once per stage reaches 6 %, not 10

**Question.** The Fifth round's safe design 3: resolve each distinct (variant, stage, entry
point, constants) once with `naga::back::pipeline_constants::process_overrides` and hand
`wgpu` the result as `ShaderSource::Naga` (`wgpu`'s `naga-ir` feature on `oag-mesh`, no
`unsafe`, no passthrough), so `wgpu-hal` finds a module with one entry point and no overrides
and returns it unchanged. Bar: about 10 % of a race launch, else docs only.

**Prototype** (not landed): `mesh.wesl`'s two variants parsed and validated once into naga IR
(the shared module created from that IR, so the WGSL is parsed once and not twice); on a
pipeline cache miss, each stage got its own module from a memo; the pipeline then carried no
constants. `cached_pipeline`'s closure received the two modules in place of the shared one.

**Measured** (Pulse PSP race walk of the Fifth round, 400 ticks, same frame-pointer build
flags, warm Mesa cache, `perf stat -e instructions:u`; baseline runs before and after the
prototype runs, the bare launches alternated):

| Build | Race walk, G user instructions | Race launch (`--race --screenshot --ticks 1`), G |
| --- | ---: | ---: |
| Baseline | 22.009, 22.009, 22.006 | 12.034, 12.032 |
| Resolved modules, overrides arena left as naga returns it | 22.958 (**+4.3 %**) | not run |
| Resolved modules, arena cleared (the prototype) | 20.632, 20.629 (**-6.2 %**) | 10.997, 10.997 (**-8.6 %**) |
| The prototype with the shared module replaced by a stub, a ceiling test | 20.590, 20.587 (-6.4 %) | not run |

The run-to-run spread is 3 M instructions in 22 G. Instruction counts do not move with load
(the runs were at load 23 to 55). The 1-tick headless screenshot of the baseline and the
prototype is byte-identical (`cmp` on the PNGs, two pairs). HD and the menu were not captured:
the result stopped below the bar first.

**The trap that cost the first attempt.** `process_overrides` documents its result as having
"an empty `overrides` arena", but naga 30.0.2 puts the arena back before it revalidates
(`back/pipeline_constants.rs`, `module.overrides = overrides;` just above the final
`revalidate`). A resolved module that still lists overrides fails `process_overrides`'s early
return (`entry_points.len() <= 1 && overrides.is_empty()`, around line 93), so `wgpu-hal`
resolved every one of the 202 stages again on top of our 44 and the launch got 4.3 % worse.
Every use of an override is a constant by then, so assigning `module.overrides = Default::default()`
on the resolved module restores the documented contract; the prototype did exactly that, and a
naga bump that changes it shows as the early return failing (a unit test on `Cow::Borrowed`
would pin it).

**Why it stops at 6 %.** `perf record` after the change (`children` percentages of the
walk): `compile_stage` fell from 25.2 % to 11.5 %, and of what is left 9.9 % is
`spv::write_vec`, which still runs for every pipeline (`wgpu-hal` keeps no SPIR-V between
pipelines, and `SEPARATE_ENTRY_POINTS` keeps every module as IR). `process_overrides` fell
from 15.3 % to 6.8 %, now all of it ours, for 44 resolved stages (counted on a 50-tick run;
the Fifth round's census found 64 keys, a difference this round did not chase). Each
resolved stage still validates twice, once inside `process_overrides` (`revalidate`, 3.7 %)
and once in `wgpu-core`'s `create_shader_module`, and neither can be skipped without `unsafe`.
The ceiling test shows the shared module's own validations are 0.2 % and not worth removing.

**What could reach the bar**, as an estimated ceiling and not a measurement, is a cache in `wgpu-hal`'s `compile_stage` keyed on (module,
entry point, constants, binding map), which also removes the 9.9 % SPIR-V write for the
repeated stages: the stages compile 44 times instead of 202, so at most about 78 % of
`compile_stage`'s 25 % (about 19 % of the launch, 44/202 arithmetic), with no change to what
is drawn. That is a patch to
`wgpu-hal` (vendored or upstream), which this lane did not make without the lead's word.
The prototype above is the cheaper half: 6 % of a race walk and 8.6 % of a bare race launch,
no `unsafe`, byte-identical in the one frame compared, about 150 lines in `oag-mesh`'s
`pipeline_cache`, and it is what a later `wgpu-hal` cache would sit on top of.

### Seventh round (2026-12-02): the sound banks and the HD pads read beside the track model

**Question.** The `race-load` thread read a circuit's files in order on one `&mut Archives`
(`race-load-transition.md`, "The rule"). Which of those reads share nothing with the rest, so
that a handle of their own runs them beside it? The shares below are re-taken off the stage log
("Reading a load from the log"), not the 2026-10-07 figures in "Where the rest goes".

**Shares, headless `--race --screenshot --ticks 1`, release build, one run each, before the change.**
The track model stage is split by three spans this round added (`track geometry read`,
`track model build`, `pad models`).

| Stage | HD Fury, Vineta K (2,697 ms) | Pulse PSP, `04_Track` (788 ms) |
| --- | ---: | ---: |
| `track model` | 878 ms (33 %): geometry read 50, build 372, **pad models 440** | 11 ms |
| `sound banks` | **350 ms (13 %)**, 46 MiB stored, 30 ms of it in the source | **58 ms (7 %)**, 1.7 MiB, 44 ms in the source |
| `livery and grid` | 155 ms (6 %) | 12 ms |
| `effects library` | 182 ms (7 %) | 14 ms |
| `track inputs` | 11 ms | 66 ms (8 %): the 4.9 MiB `track.vex` |
| the scene build (`race-build`, headless: same thread) | 700 ms | 551 ms |

The pads are 16 % of HD's load and the banks 13 %, against the old 17 % and 6 %: the banks
grew in share because the other cuts shrank everything else. On HD both are mostly decode, not
disc (`io` is a tenth of their time). On PSP the banks are mostly the source (44 of 58 ms, a
CHD's hunk decode under its lock), so the PSP gain comes from the thread's disc image of its own,
which is why a handle is opened rather than shared. The banks need no texture, model or pad; the
pads need the track model's geometry bytes and build nothing it uses.

**What changed** (`crates/raceplay/src/load/second_handle.rs`, `audio.rs`, `pads.rs`):

- `BanksJob` starts at the top of `load_view` and is collected where the serial load read the
  banks, so the report lines and the layer answers land at the same place in the same order. Its
  thread opens the same source, DLC packs and layers on a disc image of its own (`open_source_in`
  with `Options::layering()`, 1 ms on HD, 4 ms on a CHD), reads, and hands back the banks, the
  announcers, its report lines and the layer answers its reads recorded (merged into the load's
  handle once each, as a read there would have).
- `PadsJob` starts before `geometry::track_model` on an HD-shaped `.rcsmodel` and is collected
  where the pads were built; its result is dropped when the track model did not build, where the
  serial load never built the pads. The thread opens a texture sink of its own on the device the
  load's is open on (`oag_mesh::mesh_render::current_texture_sink`), so the textures go up as they
  decode exactly as before, and it holds an `oag_thread::gpu_workers` guard until it ends.
- Neither runs on the web (the load runs on a worker there that spawns none) or for a server
  extraction: `finish` then reads on the load's own handle, as it also does when the second one
  will not open.
- Two threads, not more: the Steam Deck is 4 cores and 8 threads, a CHD's long read already splits
  across all 8, and `race-music` and the scene build run beside the load. **Assumed, not
  measured on the Deck** (nothing here reaches it): HD's raw ISO takes no CHD lock, and a
  threaded read on a 4-core Zen 2 gains less than on this 24-thread desktop.

**Measured.** The player's path, `--drive` through the menus (no window, `--no-audio`, a fresh
profile each run so the picker starts on the same row), "race load (menus)" wall from the press
to the build landing (the confirm to first race frame) and the start of "race-load landed";
median of 5 interleaved triples (before, banks, banks and pads), load average 4 to 8. HD is
Vineta K (its reversed layout, one press left of the picker's default), Pulse PSP `16_Track`:

| Title | | Confirm to first frame | `race-load` done | Peak RSS |
| --- | --- | ---: | ---: | ---: |
| HD Fury, Vineta K | before | 2,428 ms | 1,648 ms | 1,399 MiB |
| | banks | 2,088 ms (-14 %) | 1,309 ms | 1,411 MiB |
| | banks and pads | **1,832 ms (-25 %)** | **1,032 ms (-37 %)** | 1,397 MiB |
| Pulse PSP, `16_Track` | before | 790 ms | 231 ms | 273 MiB |
| | banks (PSP has no pad models) | 746 ms (-6 %) | 188 ms (-19 %) | 273 MiB |
| | banks and pads (same path) | **753 ms (-5 %)** | **192 ms (-17 %)** | 275 MiB |

The two PSP rows run the same code; their gap is the run-to-run spread.

Headless `--race --screenshot --ticks 1`, median of 3 to 5 interleaved runs, the whole load
(`race load (headless)` wall, the banks thread alone for the first two titles, then the final
binary): Pulse PSP `04_Track` 769 to 747 ms (5 pairs, load 8 to 11), HD Vineta K 2,697 to 2,318
ms (banks) to roughly 2,300 ms (banks and pads, measured against the banks binary at 2,611 to
2,300 ms in one run); and the other four titles' default circuit, final binary, 3 pairs each at
load 4: Pulse PS2 993 to 959 ms (-3 %), Pure 768 to 713 ms (-7 %), 2048 1,530 to 1,356 ms
(-11 %), Omega 3,427 to 2,559 ms (-25 %). **Omega's peak RSS rises 1,348 to 1,464 MiB (+9 %)**:
its banks are 146 MiB stored, read while the track model's 1.2 GiB of textures decode, where the
serial load read them after. A handle with no read memo made no difference. HD headless peak RSS
1,156 to 1,130 MiB (banks) to 1,173 MiB (with the pads); 2048, Pure, PS2 within 1 %.
The pad thread decodes the track model's textures again (`pad models: read` 358 reads, 57 MiB,
against 78 reads in line, where the rest were memo hits), so the pads cost 510 ms on their own
thread against 440 ms in line, and 163 ms of the wait is still on the path. 2048 and Omega build
no pad models here (their `.rcsmodel` is the Vita/PS4 layout), so there is no `race-pads` thread.

**Why it is safe.** `load_sim` is untouched, so `SimSetup` is read exactly as before; the two
threads read bytes and build drawn models, both pure functions of the source. A 600-tick
autopilot `--trace-out` of HD Vineta K and of PSP `04_Track` is byte-identical before and after
(`cmp`), `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` prints
the same twelve rows (4 laps, 0 respawns each) before and after, the 1-tick screenshots compare
pixel for pixel (on HD, Pulse PSP and PS2, Pure, 2048 and Omega, and on Pulse PSP with the DLC packs mounted) (the PNG's own metadata carries the commit), and the loader report (every `sfx:`
line, 858 lines on HD) diffs clean with the player's override layer answering two banks.
Exiting during the loading screen on HD at 30, 120, 300 and 600 ticks waits for `race-load` and
`race-pads` and returns 0 (`drive_ground_truth` tests for the exit pass).

**Dropped or left.** Nothing was dropped. The pad thread is slower than the pads in line because it
re-reads and re-decodes what the track model's reads left in the first handle's memo; handing the
two handles one read memo would remove the second inflate of those 57 MiB, at the cost of a lock
and a decision on whose bytes a memo hit may be. `effects library` (188 ms) and `livery and grid`
(135 ms) are the next independent HD stages on the one thread.

### Tenth round (2026-12-02): the circuit's reads before LAUNCH

LAUNCH RACE starts the load, but the circuit is fixed when Track Select confirms, with Ship
Select in between. `oag_raceplay::Prefetch` (`crates/raceplay/src/load/prefetch.rs`) starts
there: a thread (`race-prefetch`) opens a disc image of its own (`second_handle::open_plain`),
reads what the circuit alone fixes through the functions the load reads it with, and leaves each
entry in a `oag_assets::read_ahead::ReadAhead` store. The launch hands the prefetch to the load
(`LoadWorker::spawn_ahead`); the load's `Archives` answers its first read of each name from the
store instead of the disc (`Archives::taking_read_ahead`).

**What it reads**: the circuit's `.vex`, a 2048 circuit's collision container, HD's baked
`.probes` and its `sky.gtf`. Per title that is `track.vex` (4.9 MiB) on Pulse and Pure, the
`.vex` (1.5 MiB), the probes (6.3 MiB) and the sky (12 MiB) on HD, and the model container beside
the track file where the track file points outside itself (HD's 19 MiB, Omega's 31 MiB). **Not the team's files,
handling, weapons or the craft** (the stage table: `craft handling`, `global tunables`, `weapon
tables` and `roster` read 0.1 to 0.6 ms on HD and 0.3 to 1.8 ms on PSP, nothing to hide).

**What can go stale, and why nothing can.** A taken entry is the entry the load would have read:
the store keeps the archive each entry came out of and answers a name only for that archive, and
never for a name a layer (override, mod, fallback) answers, so a changed source, pack or layer
is a miss and the disc is read as before (`a_read_ahead_answers_the_load_only_from_the_archive_it_was_read_out_of`).
What the prefetch was read for is checked besides (source, craft source, DLC folders, circuit):
a launch for another race ignores it. The prefetch is dropped on Back from either picker, and
by a new pick (a drop stops it between reads). **The reader is told to stop when the load
starts**: it never competes with the load for the disc or the cores, and LAUNCH never waits on
it; what it holds stays for the load. Nothing the simulation reads depends on it: the bytes are
the same whenever they are read, and every seeded step (the roster, the sim seed) stays in the
load after the press.

**The read memo's 1 MiB entry cap.** A taken entry goes through the memo as a disc read does
(kept up to 1 MiB, counted a miss) and, when it is over the cap and at most 8 MiB, is also held
apart (`ReadMemo::keep_taken`) and answered to a repeat read as a miss, outside `summary()`. So
the load's own report line (`archive reads: N of M answered from the read memo ...`) is the same
whether or not the prefetch finished first (`a_pause_on_ship_select_hands_the_circuit_to_the_load_and_changes_nothing_it_reads`
compares it, and the race's state hash tick by tick). The `.vex` on PSP is read twice by the
load (in `track inputs`, then again under `effects library`) and was never memoised, being
4.9 MiB; with the prefetch the second read is the held copy. Without a prefetch it is still read
twice (open, below).

**Reproducing.** Under a scratch profile (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`), once
per binary and per dwell, reading the `race load: confirm to first race frame` line and the peak
RSS (`/usr/bin/time -f %M`):

```sh
RUST_LOG=warn,oag=debug oag-game data/images/pulse-psp-eu.chd --no-audio --no-intro --seed 7 \
  --drive 'boot; select racebox; press cross; until page=race; select launch_race; press cross;
           until screen=picker; press cross; until screen.id=ship-select; wait 2000; press cross;
           until stage=race within 8000; draw; quit'
```

`OAG_NO_READ_AHEAD=1` in front is the run without the read-ahead; `wait 1` is no dwell; the
base binary is this change's first commit (the `wait` step and the confirm line, no prefetch),
which stands in for `main`. HD is the same line on `hdfury-ps3-eu-dec.iso`, Omega on
`omega-ps4-eu.pkg`.

**Measured.** `--drive` through the menus (no window, `--no-audio`, a fresh profile per run), the
new `wait N` step dwelling on Ship Select (ticks are unpaced in a drive and cannot dwell), the new
`race load: confirm to first race frame` debug line, median of 5 to 7 interleaved runs of the
binary without the prefetch ("base": the same tree one commit earlier) and with it, peak RSS from
`/usr/bin/time`; load average 3 to 7 for the figures below. "Dwell 1" is no wait (the walk's own
frames leave 200 to 300 ms between Track Select and the press); "dwell 2000" is 2 s on Ship Select.
Default circuit of each title (Pulse PSP `16_Track`, HD `15_Anulpha_Pass`).

| Title | Dwell | Base: confirm to first frame | Read-ahead | `race-load` landed, base to read-ahead | Peak RSS, base to read-ahead |
| --- | --- | ---: | ---: | ---: | ---: |
| Pulse PSP | 1 ms | 917 ms (909-923) | 863 ms (851-893), **-6 %** | 302 to 249 ms | 335 to 344 MiB |
| Pulse PSP | 2,000 ms | 931 ms (908-973) | **808 ms (788-861), -13 %** | 318 to 182 ms | 316 to 324 MiB (+3 %) |
| HD Fury | 1 ms | 1,836 ms (1,811-1,868) | 1,818 ms (1,782-1,859), -1 % | 1,067 to 1,064 ms | 1,403 to 1,426 MiB |
| HD Fury | 2,000 ms | 1,827 ms (1,818-1,859) | 1,818 ms (1,743-1,844), **-0.5 %, inside the spread** | 1,092 to 1,068 ms | 1,349 to 1,371 MiB (+1.6 %) |
| Omega | 2,000 ms | 5,811 ms | 5,844 ms, no change | no change | 1,536 to 1,524 MiB (3 runs each) |

**Pulse PSP gains 13 % with a 2 s dwell, and the two ranges do not overlap. HD gains nothing
measurable, and Omega nothing**: the cost of the circuit's reads on HD is inflate and texture
decode, not the disc, and the entries the prefetch may hold are the small ones (the stage table
below: `track inputs` 5.0 to 2.7 ms, `circuit staging` 18.5 to 3.3 ms, `sky and pad models` 64.9
to 46.4 ms). The decode is a later change (starting the textures at circuit select), not this one.

Per stage, 2 s dwell, one run each, load 2:

| Stage (`race-load`) | PSP base | PSP read-ahead | HD base | HD read-ahead |
| --- | ---: | ---: | ---: | ---: |
| `track inputs` | 59.9 ms, 1 read, 4,987 KiB | **1.0 ms, 0 reads** | 5.0 ms | 2.7 ms, 0 reads |
| `effects library` | 76.1 ms, 71 in the source | **21.2 ms** (the second `track.vex` read) | 189 ms | 200 ms |
| `circuit staging` | 0.2 ms | 0.2 ms | 18.5 ms, 5 reads | **3.3 ms, 4 reads** |
| `sky and pad models` | 4.4 ms | 7.9 ms | 64.9 ms | **46.4 ms** |
| the prefetch itself | | 81 ms, 1 entry | | 49 ms, 3 entries, 20 MiB |

**The model container, and the allocator behind its first removal.** The first version read the
model container beside the track file (HD's `track_reversed.rcsmodel`, 19 MiB; Omega's 31 MiB) in
the prefetch: Omega's peak RSS rose 1,525 to 1,825 MiB (+20 %, three runs each) for no time gained,
and the read was taken out. The cause is glibc's dynamic mmap threshold: freeing a buffer that size
on the prefetch's thread raises it to that size for the whole process, so the load's texture buffers
then come from the heap and fragment it. `oag-game` now pins the threshold at start-up
(`docs/architecture/memory.md`, "The mmap threshold": Omega's menu-path peak 1,535 to 1,414 MiB on
its own), and the container is read by the prefetch again: with the pin, Omega's peak is 1,414 MiB
with and without it (below `main`'s 1,535), confirm to first frame after a 2 s dwell 6,786 to 6,572
ms (inside the spread), HD 2,252 to 2,226 ms, 1,102 to 1,115 MiB. The container buys little
(`track geometry read` 41 to 33 ms is the disc's share on HD); it is read here because it costs
nothing now.

**Why it is safe.** The race's state hash is identical tick by tick with the read-ahead, without
it (`OAG_NO_READ_AHEAD=1`) and after a back-out to another circuit; the 1-tick screenshots are
pixel for pixel equal (PNG data compared, the file's metadata carries the commit) on Pulse PSP
with the read-ahead, without it, after a back-out and against the base binary, and on HD against
the base binary; the loader's memo line is equal in all of them. Reverting the load's take turns
the dwell test red (nothing taken); keeping every taken entry in the memo's own counters turns it
red on the memo line (`46 of 556 ... 162 entries, 7693 KiB` against `45 ... 161 entries, 2706 KiB`).
`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` is all twelve
clean (4 laps, 0 respawns) with identical lap times and tick counts before and after, and prints no
shield figures.

**Open.** The Deck is unmeasured (the prefetch is one more thread on a 4-core machine for the
length of a dwell). Pulse PS2, Pure and 2048 run the same code and were not timed. The reads the
ship fixes are too small to matter on PSP and HD and are not prefetched.

## Reading a load from the log

A race load prints where its wall clock went, so a number in this page can be
re-read off a launch instead of re-profiled. The helper is
`oag_assets::load_trace` (`crates/assets/src/load_trace.rs`): the lowest crate
that `oag-raceplay`, `oag-sound`, `oag-mesh` and `oag-game` all reach and that is
not a simulation crate, and the one that reads an archive, so the per-entry
line has no other home. It is a span helper and call sites, not a profiler: a
`phase("name")` ends the thread's previous top-level stage and starts the next,
a `span("name")` nests inside it, and a thread that works for the load
`join()`s it (`race-load`, `race-build`, and `join_concurrent()` for
`race-music`). With no load open every call is a thread-local read.

```sh
RUST_LOG=warn,oag=debug oag-game data/images/pulse-psp-eu.chd --no-audio --race \
    --screenshot out.png --ticks 1                  # headless: load, then the scene build
RUST_LOG=warn,oag=debug oag-game data/images/pulse-psp-eu.chd --no-audio --no-intro \
    --drive 'boot; select racebox; press cross; until page=race; select launch_race;
             press cross; until screen=picker; press cross; until screen.id=ship-select;
             press cross; until stage=race within 4000; ticks 1; quit'   # the player's path
```

- **`debug`: one line per stage as it closes**, `load stage: <name> on <thread>:
  <ms> ms`, plus `<n> read(s), <KiB> stored, <KiB> inflated, <ms> ms in the
  source` for a stage that read an archive. A stage's reads are its thread's
  totals between its start and end, so a call site names a stage and nothing
  more. Then **one table at the end of the load**: start, took, thread, reads,
  stored bytes, time in the source, the stage (nested stages indented), and
  `unaccounted`.
- **`trace` (`RUST_LOG=warn,oag_assets=trace`): one line per archive entry**,
  `load read: <archive file> <entry>: <n> B stored, <n> B inflated, source <ms>
  ms, decode <ms> ms, memo miss` (`no memo` for archives that keep none: the boot,
  the front end), or `<archive file> <entry>: <n> B, memo hit`. A neighbour read
  (`read_preceding`, `read_following`) names `entry before <name>`. "Source" is the
  time inside the disc source's `read`, which on a CHD **includes the CHD's own
  hunk decode**; "decode" is the rest of the call (LZSS, inflate, the layer
  lookup). A PSP WAD entry is stored, so its decode is 0.
- **The `reads` column counts reads of the disc source**, a directory or a manifest
  included, not entries, and `stored` is what those reads returned (the compressed
  bytes where an entry is compressed). A memo hit adds nothing to either.
- **What "accounted" means.** The share of the wall clock from `begin` to
  `finish` that some top-level stage was running for, the union of their
  intervals, so two threads busy at once explain that moment once. Threads that
  run beside the load (`race-music`) are listed under "concurrent" and are not
  in it. What is left is the poll between `race-load` finishing and the frame
  loop noticing, and the frame the build lands on.
- **Where it begins and ends.** The menu path begins in
  `Session::start_race_loading` and ends where `advance_race_build` takes the
  finished scene; the `--race --screenshot` path begins before `race::load` and
  ends once `Scene::new` and its attachments are built, on the main thread. The
  loader report (`race::Loaded::report`) is untouched: tests and `--dry-run`
  compare it line for line. The terminal's default filter shows none of this; the
  log file's default (`oag=debug`) writes the stage lines and the table on every
  race, about fifty lines (`logging.md`, "The log file").
- **Adding a stage** is one line, `oag_assets::load_trace::phase("name")` where
  the work starts (or a `span` bound to a variable). The drive test
  `drive_ground_truth::load_trace` fails when `race-build` stops reporting.

Pulse PSP, the player's path (`--drive` above), measured 2026-12-02 on the
branch that added the helper (`ee8061b1d`, release build), the development desktop
at load average 13, `--no-audio`, 790 ms wall and 99.6 % in stages:

```
race load (menus): 789.6 wall, 786.7 in stages (99.6 %)
   start     took  thread         reads    stored       io  stage
     0.0      4.7  main               0     0 KiB      0.0  launch: loading screen, worker spawn
     0.2     13.3  race-load          6    18 KiB      0.6  open sources
    13.6     60.8  race-load          1  4987 KiB     60.1  track inputs
    74.4      0.2  race-load          1     2 KiB      0.1  craft handling
    ...
    77.6      8.4  race-load          8   602 KiB      8.1  assemble sim setup
    86.1     11.4  race-load         26   254 KiB      5.3  livery and grid
   100.9     10.2  race-load          0     0 KiB      0.0  track model
   117.7     22.8  race-load          6   103 KiB      1.4  gantry and visibility
   140.5     13.3  race-load         33   736 KiB     11.5  effects library
   153.9     53.5  race-load          8  1707 KiB     40.6  sound banks
   207.7      6.9  race-load         11   290 KiB      3.4  hud
   214.6     14.7  race-load         10   128 KiB      1.9  cockpit, intro and clouds
   230.5      1.1  main               0     0 KiB      0.0  race-load landed: spawn race-build
   231.9      0.8  race-build         0     0 KiB      0.0  scene: targets and shadow maps
   232.7     65.8  race-build         0     0 KiB      0.0  scene: sky, track shine, caustics
   298.5    204.5  race-build         0     0 KiB      0.0  scene: track drawable
   503.0     54.2  race-build         0     0 KiB      0.0  scene: craft
   557.2     24.3  race-build         0     0 KiB      0.0  scene: collision, pads, gantry
   581.5     89.9  race-build         0     0 KiB      0.0  scene: shields, wrecks, plumes
   671.4     42.6  race-build         0     0 KiB      0.0  scene: weapon models
   714.0      8.7  race-build         0     0 KiB      0.0  scene: exhaust, sparks, beams, shadow, post
   722.7     55.2  race-build         0     0 KiB      0.0  scene attachments
   777.9      4.6  race-build         0     0 KiB      0.0  race start (simulation)
   782.8      5.5  race-build         0     0 KiB      0.0  warm up
   789.6      0.0  main               0     0 KiB      0.0  race-build landed: arrange the race
concurrent with the load, not counted above:
     0.2     20.5  race-music         7  2228 KiB      3.1  fetch the race music
unaccounted: 2.9
```

(Rows with nothing to say are dropped from the excerpt; the log has every one.)
`race-load` is 231 ms and `race-build` 558 ms, so on this machine the scene build,
not the disc, is the load: `scene: track drawable` alone is 204 ms. The same run
on the headless path (`--race --screenshot`, where one thread does both and the
race music is waited on) is 729 ms, 100 % in stages. The other titles' headless
totals, same build and machine: Pulse PS2 1,017 ms, Pure 765 ms, HD Fury 2,293 ms
(`track model` 714 ms of it), 2048 1,504 ms (`track model` 515 ms), Omega 3,162 ms
(`track model` 949 ms, `sound banks` 874 ms). All are 100.0 % in stages: on the
headless path the phases are contiguous, so that share is a property of the
method there, and the menu path's 99.6 % is the measured one.

### Watching a load on the overlay

With `graphics.perf_overlay = dev` the bottom-left corner lists what is loading now: one row
per thread with a stage open, its name, the innermost open stage, how long that has been going
on, and the bytes the thread has taken from the disc source since the stage began (blank where
it has read none). A row goes when the thread's stage ends. Any other mode draws nothing and
records nothing: the view is off until `oag_assets::load_trace::live::set(true)` (the frame
loop sets it from the setting every frame, and a race launch sets it before it starts the
load).

It reads the same stages as the log, so it needs neither a trace nor `debug`:
`load_trace::live` keeps, per thread that joined while the view was on, the stack of open stages
and a counter the archive reads bump, and `oag_present::perf::load` draws the rows. A thread
that has no load to join takes `load_trace::watch()` (the menus' `menu-source` and `menu-spare`
workers do), which shows on the overlay and never enters a trace table. What the log prints is
unchanged.

On Pulse PSP EU the loading screen shows `race-load` through `open sources` to `cockpit, intro
and clouds`, `race-banks` (`sound banks: read`, with its megabytes) beside it for a few frames,
then `race-build` on `scene: sky, track shine, caustics`, where the shader compile sits. `race-build` is
spawned when `race-load` lands, so those two never share a frame. The pause menu's foliage
build (below, "Foliage pipelines at the switch to depth") runs on a `foliage` worker and shows
as `foliage pipelines` while it compiles; work done on the frame thread itself cannot appear,
because the overlay is drawn by the thread that is blocked doing it. `just test-data` runs `load_overlay_ground_truth`, which reads the corner
of a real loading-screen frame under `dev` and under `fps`.

An idle frame costs one atomic read in `live::rows` (17 ns, opt-level 0) and an empty-slice
check in `perf::load::draw_list` (16 ns); six rows cost 0.4 µs to read and 5 µs to lay out.

### Eighth round (2026-12-02): a Pulse PSP race launch builds fewer pipelines, 13 % fewer instructions

**Question.** Cut at least 10 % of the user instructions of a Pulse PSP race launch
(`--race --screenshot --ticks 1`, `pulse-psp-eu.chd`, `04_Track`), the screenshot unchanged
and Pulse PS2 not worse, without touching `wgpu`, `naga` or `wgpu-hal` (the Sixth round's
stage cache stays declined).

**Method.** The frame-pointer release build of "Method", `perf stat -x, -e instructions:u`,
the old binary and the new interleaved, five runs each for PSP and PS2 and three for the
others, `XDG_*` on a scratch profile whose log directory is emptied before every run (a log
directory that keeps growing adds about 8 M instructions per run, which reads as drift).
Ranked with `perf record -e instructions:u -c 2000000 --user-callchains --call-graph fp`.

**Baseline** on main at the start of the round (fbc7005f3; wall clock and peak RSS from
`/usr/bin/time` on the frame-pointer build, load average 5 to 9):

| Title (circuit) | User instructions | Wall | Peak RSS |
| --- | ---: | ---: | ---: |
| Pulse PSP (`04_Track`) | 10.43 G | 0.81 to 0.84 s | 268 MB |
| Pulse PS2 | 25.97 G | 1.09 to 1.11 s | 365 MB |
| Pure | 10.53 G | 0.83 to 0.85 s | 288 MB |
| HD Fury (Vineta K) | 34.56 G | 2.69 to 2.76 s | 1,208 MB |
| 2048 (Altima) | 28.48 G | 1.61 to 1.66 s | 487 MB |
| Omega (Tech De Ra) | 78.80 G | 3.40 to 3.48 s | 1,415 MB |

**Where the PSP launch went** (inclusive, of 10.43 G): creating render pipelines 48.8 %
(`process_overrides` alone 35 %), CHD LZMA 17.6 % (about 9.6 MB of hunks, all of it read),
the soundtrack threads 14.5 % (`music-discs` 10.5 %, `music-survey` 4 %), CHD map decode
5.9 %, shader modules 2.9 %, `SwapConflicts::find` 2.1 %. A census of a 400-tick race found
85 mesh pipelines created and 31 ever bound. The PS2 launch is CHD LZMA (54.8 %, of which
the `race-music` thread's `PS2MUSIC` is most) and pipelines (18 %).

**Cuts**, each measured alone against the one before (spread 2 M instructions):

| Commit | PSP launch | Change |
| --- | ---: | ---: |
| main | 10.430 G | |
| An overlay drawable builds only its blended pair (`mesh_render::build`, `Depth::Overlay`) | 9.76 G | -6.5 % |
| The pipeline cache keys a stage on the overrides its entry points read (`pipeline_cache::Key`, `oag_shader_check::override_reads`) | 9.52 G | -2.4 % |
| Foliage pipelines only when the race sorts by depth (below) | 9.058 G | -4.8 % |
| **All three** | **9.058 G** | **-13.2 %** |

1. *Overlay pairs.* An overlay (`Depth::Overlay`) draws only through `blend_pipeline`, yet
   it built every slot of the solid set, the cutouts, the culled and unwritten variants, the
   additive twins, the stamp and the foliage pair. It now builds the blended pair and points
   every other slot at it: 11 of the 85 pipelines.
2. *Override reads in the cache key.* Two pipelines that differ only in an override their
   stages never read compile to the same code, but the cache keyed every constant. The build
   script walks each linked shader's naga IR (each entry point and every function it calls,
   for `Expression::Override`) and writes a table per artifact; the key keeps only the
   constants either entry point reads. An override used at global scope or an array size
   still pending makes the table empty, which the key reads as "every constant".
3. *Foliage pipelines at the switch to depth.* The foliage pair (`mesh_render::Foliage`,
   8 pipelines on a Pulse circuit: two distinct sets) is drawn only under
   `ScenerySort::Depth`. A race that starts under another sort keeps each distinct pair as a
   `FoliageRecipe`, one per set of pipelines, and `Session::apply_setting` hands every race on
   the stack's unbuilt recipes (`race::Scene::pending_foliage`) to a `foliage` worker
   (`Session::build_race_foliage`) when the setting changes to `depth`; a race started under
   `depth` builds them at load as before. **That switch no longer stalls the frame**: the build is
   6 or 7 pairs and 116 to 139 ms (the count differs between runs of one walk, not explained; the
   circuit's advert billboards, which carry a foliage pair, are the first suspect) and used to run
   inside the frame the menu row changed on (Pulse PSP, release build, headless `--drive`); the
   frame now spends 3 to 5 ms in `apply_setting` and the pause menu draws on while the worker
   compiles. **A scene sorts by depth only once every pair it has is built**
   (`race::Scene::foliage_ready`, read where the frame's view pass takes its `foliage_depth`):
   resuming before the worker is done draws the race in the sort it had, whole, and the first
   frame after the last pair lands draws by depth. The alternative, resuming only when the build
   is done, moves the stall to the resume frame; drawing each foliage mesh by depth as its pair
   happens to finish mixes two sorts in one frame. `foliage_missed` (a draw that wanted foliage
   depth before its pair existed, counted and warned about once) stays the safety net and reads
   0. The worker takes `load_trace::watch()` (the `foliage pipelines` row on the dev overlay) and
   is a GPU worker (`oag_thread::gpu_workers`). It calls `Recipe::build` on a thread with no
   `pipeline_cache` scope open, the state the main thread's build was in, so the pipelines are
   the uncached ones the frame thread made and the pixels match; the cache is a `thread_local` and
   this change does not touch it. A recipe builds once (`OnceLock`), so a second switch while the
   worker runs only waits on it. A script's `config graphics.scenery_sort=depth` returns at once
   as the menu row does: `until foliage_pending=0` waits for the worker.

**Pulse PS2** (5 runs each, interleaved): 25.966 G to 24.905 G (**-4.1 %**), wall 1.11 s to
1.01 s. **Pure**: 10.53 G to 8.93 G (-15.3 %). **Omega**: 78.80 G to 78.70 G (-0.1 %).
**HD** 34.56 G to 34.69 G (+0.4 %) and **2048** 28.48 G to 28.67 G (+0.7 %): the same 2048
count appears with only the first cut and disappears with the second (28.481 G, base level),
and `perf record` puts the difference in `oag-mesh` code none of the cuts touch (the PVRTC
decode, `gxt::Texture::level_rgba`, `mip_chain`, the RCS scan), whose inlining moves when the
crate is rebuilt. It is code layout, not work added.

**Wall clock on the player's path.** `--measure-race-load 2` on Pulse PSP in an Xvfb display
with lavapipe (software Vulkan, where a pipeline compile is far dearer than on a GPU), three
runs each, load 9 to 13: run 2's confirm to first race frame 10,110 / 10,221 / 12,376 ms
before, 6,967 / 6,988 / 7,347 ms after (median **-32 %**). On a real GPU the share is the
launch's 48.8 % pipeline cost, not this.

**Pixels.** The 1-tick screenshot is identical (decoded RGBA) on all six titles; the PNG's
`iTXt` names the commit, so the files differ in those bytes only. 300-tick captures of PSP,
PS2 and Pure under both sorts, and Platinum Rush White's fly-by of
`scenery_sort_ground_truth` under both sorts (tinted and reversed, where `depth` and
`original` differ by 125,606 pixels), are identical to main's. A race walked from the menus
under `depth`, one started under `original` and switched in the pause menu, and main's
`depth` race give the same frame 240 ticks after resuming (11,693 pixels apart from
`original`'s). `scenery_sort_ground_truth::switching_to_depth_in_the_pause_menu_builds_the_foliage_before_a_frame_needs_it`
fails with the `build_race_foliage` call removed (`until foliage_pending=0` never holds), and
`raceplay`'s `a_scene_keeps_its_sort_until_its_last_foliage_pair_is_built` fails with the
`foliage_ready` term dropped from the view pass (the first frame counts a missed pair).

**The foliage worker** (release build, headless `--drive`, Pulse PSP, three runs each,
interleaved with main's binary, load average 47 to 52, so every figure is inflated):

| | `apply_setting` on the frame the row changed | Worst of the next 14 pause-menu frames |
| --- | ---: | ---: |
| main | 320 / 170 / 123 ms | 7.6 / 1.7 / 1.6 ms |
| worker | 4.9 / 3.1 / 2.9 ms | 5.1 / 1.7 / 1.3 ms |

The worker builds 6 or 7 pairs in 120 to 139 ms at load 5 to 10 (208 to 329 ms at load 50) and
its `foliage pipelines` row is on the dev overlay while it does. Resuming at once (the
`scenery_sort_ground_truth` script) reaches `sim_tick` 700 with the race drawn in the previous sort
until `foliage_pending=0`, `foliage_missed=0` throughout, and that frame is identical (decoded
RGBA) to main's, which built before the menu returned, and 1,386 pixels apart from `original`'s.
The figures come from a throwaway timing patch applied to both binaries: `apply_setting` timed
inside the drive's `config` step, `Session::frame` timed per drive frame, and a draw forced on
every drive frame (a drive otherwise draws only the frames it is asked for, so the frame times are
the drive's own on the workstation's GPU, not a presenting window's). A window's worst frame during
the switch was not measured: `--frame-log` needs a window, and an Xvfb window runs on lavapipe,
where a pipeline compile and a frame are both far dearer and the comparison means nothing.
**Resuming mid-build draws the previous sort, shown:** `config graphics.scenery_sort=depth; select
continue; press cross; until stage=race; expect foliage_pending!=0; screenshot` (6 of 7 pairs still
unbuilt at `sim_tick` 63) is identical in decoded RGBA to the same script without the `config`, the
race on `original`.

**Threading.** The foliage build runs on its own worker (item 3), so on a Steam Deck (4 cores)
the thing to watch is the worker competing with the race's and the menu's threads, not a frame
that stalls; not measured there.

**Dropped.**

- `SwapConflicts::find` (`oag_render::pvs`) on a sorted `Vec` instead of a `BTreeMap`:
  9.519 G to 9.589 G (+0.7 %), reverted.
- Deduplicating foliage recipes on the constants their entry points read rather than on
  every constant: the same 6 or 7 pairs and the same 116 to 135 ms, reverted.
- The soundtrack threads are the first open of every other disc on the search path (its
  PSARC index, its CHD map), not a repeat; a memo has nothing to hit within one launch.
- Weapon model pipelines (`build_all`, about 8 unbound in a 400-tick race) are bound the
  first time a weapon fires; building them later would be a hitch in play.

**What is left** in the PSP launch at 9.06 G (inclusive): pipeline creation 41 %
(`process_overrides` 30 %, `compile_stage` 23 %, overlapping: the declined `wgpu-hal` stage
cache), CHD LZMA 20 % (data the race reads), the soundtrack threads 17 %. Smaller and
unmeasured as cuts: the race disc's CHD map decoded twice (the main thread opens it by an
absolute path, `music-survey` by a relative one, about 1 %) and 226 hunks the main thread
decompresses more than once (about 0.7 %).

### Ninth round (2026-12-02): an HD launch decodes each texture and each waveform once, 18 % fewer instructions

**Question.** Cut at least 10 % of the user instructions of an HD Fury race launch
(`hdfury-ps3-eu-dec.iso`, Vineta K, `--race --screenshot --ticks 1`), the screenshot unchanged,
plain HD (`hd-psn-eu`) checked too, the menu path's confirm to first race frame not worse.

**Method.** As the Eighth round: frame-pointer release build, `perf stat -x, -e instructions:u`,
old and new binaries interleaved, five runs each, a scratch profile emptied before every run.
The duplicate census groups the `memo miss` lines of a `RUST_LOG=warn,oag=debug,oag_assets=trace`
run by lower-cased path with the leading `/` stripped. A first PSN run read 76.5 G: a cold Mesa
shader cache counts as user instructions, so the first run of every binary is discarded.

**Where it went** (main at 3788977c2, of 33.86 G): inflate 24 %, of which 165 MB of the 378 MB a
launch inflates is an entry inflated again; the `race-banks` thread 16 %, of which the PS-ADPCM
decode alone is 12 % of the launch; pipelines 18 %; the `race-pads` thread 13 %.

- *Textures.* `skin`, `pad_ne` and `hull_normal` each kept a picture memo per model build, so
  the track model and every pad class (on the `race-pads` thread since the Seventh round)
  read and decoded the floor, pit and pad textures again: `ds_sf_ne.gtf` and `ds_pit_ne.gtf` six
  times each. They inflate to 1,398,272 B, just over the read memo's 1 MiB cap, and the memo's
  64 MiB was full anyway; raising the cap would pin about 134 MB more per load.
- *Waveforms.* A cue record, a layer timeline and a crossfade table each decode the waveforms
  they bind, per cue: 90 MB of waveform data decoded for 14 MB of distinct waveforms (the four
  `~ABRes` loops 42 times each).

**Cuts**, each measured alone against the one before (spread under 30 M):

| Commit | HD Fury launch | Change |
| --- | ---: | ---: |
| main | 33.858 G | |
| `oag_mesh::mesh::rcs::shared_pictures`: one memo per load for the track model and the pads, shared with the `race-pads` thread; `skin`'s pictures | 31.524 G | -6.9 % |
| the same for `pad_ne` and `hull_normal` (a packed normal map is its own decode in the key) | 30.831 G | -2.2 % |
| `oag_sound::sfx::pcm_memo`: a waveform decoded once per bank load, keyed on its exact bytes and codec; `oag_audio::Sound` holds `Arc<Vec<i16>>`, so the cues share one copy | **27.552 G** | **-10.6 %** |

The memo's key carries the decode and whether a texture sink was open, because a picture decoded
under a sink holds a view and no texels (`without_texture_sink`'s caller reads texels). A second
thread asking for a path in flight waits for the first decode (`OnceLock`). It is opened only
around the track model and the pads, which read through `stages::reader` on one source; the
livery's reader rewrites paths, so it does not share one.

**Results**, the final build, median of five interleaved (Omega and the four smaller titles
three), load average 7 to 55 (instruction counts do not move with load; RSS is `/usr/bin/time`'s peak):

| Title | Instructions before / after | Peak RSS before / after |
| --- | ---: | ---: |
| HD Fury, Vineta K | 33.862 G / **27.551 G (-18.6 %)** | 1,198 / **958 MB** |
| HD PSN, Vineta K | 32.176 G / **25.881 G (-19.6 %)** | 1,178 / 942 MB |
| Omega, Tech De Ra | 78.359 G / 78.245 G (-0.1 %) | 1,550 / 1,548 MB |
| Pulse PSP | 7.619 G / 7.546 G (-1.0 %) | 220 / 213 MB |
| Pulse PS2 | 23.465 G / 23.437 G (-0.1 %) | 319 / 315 MB |
| Pure | 7.435 G / 7.443 G (+0.1 %) | 237 / 236 MB |
| 2048, Altima | 27.139 G / 27.115 G (-0.1 %) | 447 / 441 MB |

Pure's +0.1 % is the memo copying the key bytes of waveforms its banks bind once each. The
first version of the memo held `Arc<[i16]>`, which made `Sound::new` copy every `Vec` it was
given: a PS2 race song (35 MiB of PCM) was held twice for a moment, PS2 peak RSS 318 to 350 MB,
Pure 237 to 264, 2048 447 to 467. `Arc::new(Vec)` moves instead. Hashing every waveform byte
with the standard hasher cost Pure 0.1 % more; the memo hashes the length and three 16-byte
windows and still compares every byte before it answers.

**The player's path**, `--drive` through the menus (headless, `--no-audio`, Vineta K reversed,
one press left of the picker's default, fresh profile per run), five interleaved pairs, load 5
to 13 (PSN: a second set of five at load 3 to 8, the first set at the same load had one slow
outlier per binary):

| Title | | Confirm to first frame | `race-load` done |
| --- | --- | ---: | ---: |
| HD Fury | before | 1,866 ms | 1,064 ms |
| | after | **1,784 ms (-4 %)** | **941 ms (-12 %)** |
| HD PSN | before | 1,686 ms | 968 ms |
| | after | **1,591 ms (-6 %)** | **880 ms (-9 %)** |

The headless stage table (HD Fury, median of three, ms): `sound banks: read` 352 to 160,
`pad models: read` 530 to 390, `pad models: wait` 145 to 23, `track model` 585 to 446; the
whole headless load 2,045 to 1,880 ms. Nothing else moved by more than the spread.

**Why it is safe.** Both memos answer with the decode of exactly the bytes asked for (the
texture memo by path on one source, the waveform memo by the bytes themselves). The 1-tick
screenshots of all seven titles compare equal pixel for pixel (`magick compare -metric AE`: 0),
and so do 900-tick autopilot frames of HD and Pulse PSP; a 900-tick `--dump-audio` WAV of each
of those two races with `--no-soundtrack` (peaks 0.94 and 0.95) is byte-identical (`cmp`), Pulse
PSP's because the waveform memo runs on every title's banks. The loader report diffs in two debug
lines only: the read memo's counts and the scene build's `texture upload 148/1048 reused`
becoming `475/1039` (textures shared by `Arc` dedupe at upload, as in the 2048 case above).
`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`: twelve of
twelve `clean lap ... laps 4 respawns 0`, as on main. No simulation crate changed.

**What is left** (final build, inclusive, of 27.55 G): pipeline creation 22 %
(`process_overrides` 16 %); particle sprites 11 % (`Sprite::from_gtf` per effect: the plasma
rings texture is read four times); the `race-pads` thread 9 % (its own material reads on a handle
with no shared memo); the race music's MP3 decode 10 % on its own thread.

### Eleventh round (2026-12-02): a particle sprite decodes once per load, HD Fury launch 6.3 % fewer instructions

**Question.** At least 5 % fewer user instructions for an HD Fury Vineta K launch
(`--race --screenshot --ticks 1`) from decoding each particle sprite once per load
(left open by the Ninth round: `plasmarings_1024x1024.gtf` read and decoded four times,
`explosion_fijets_8x8.gtf` three, each over the read memo's 1 MiB cap).

**Method.** As the Ninth round: frame-pointer release build of main (`40ce19e54`) and of the
change, `perf stat -x, -e instructions:u`, interleaved, a scratch profile emptied before every
run, the first pair of each title discarded (HD five kept, the other titles three), peak RSS from
`/usr/bin/time`. Load average 23 to 98 over the session (instruction counts do not move with
load).

**The cut.** `oag_raceplay::assets::sprite_memo`: `particle_effect` asks the memo for each sprite
by its archive entry before it reads and decodes it, and the effects loop of `load::view` opens
the memo around itself, so one scope is one load's one archive set. A sprite is `Arc` pixels, so
every effect's clone shares the one decode; a sprite that did not decode is remembered too. The
per-effect `sprite(s) read` and `not read and drawn procedurally` report lines are unchanged.

| Title | Instructions before / after (median) | Peak RSS before / after |
| --- | ---: | ---: |
| HD Fury, Vineta K | 29.102 G / **27.255 G (-6.3 %)** | 1,013 / **945 MB** |
| 2048, default circuit | 28.533 G / 28.153 G (-1.3 %) | 485 / 477 MB |
| Omega, default circuit | 79.076 G / 78.199 G (-1.1 %) | 1,530 / 1,546 MB |
| Pulse PS2 | 26.324 G / 26.317 G (-0.03 %) | 392 / 392 MB |
| Pulse PSP | 10.238 G / 10.238 G (0) | 272 / 271 MB |
| Pure | 9.169 G / 9.169 G (0) | 287 / 287 MB |

Spread of the five HD runs per binary under 20 M. Pulse PSP and Pure embed their sprites in the
`.pob` and never reach the memo; Pulse PS2's `.pct` sprites repeat little. Omega's peak is 16 MB
higher: the memo keeps every distinct sprite until the effects loop ends, where the old loop let
each go once the sheet had packed it. HD's `effects library` stage reads 106 to 101 entries and
inflates 22,046 to 15,219 KiB (`RUST_LOG=warn,oag=debug`, the stage line); its wall time at load
44 read 422 to 340 ms (median of three, noise at that load; the instruction count is the figure).

**Where the 1.87 G went** (`perf record -e instructions:u -c 2000000 --user-callchains --call-graph fp`,
HD Fury Vineta K, main before and after the merge, both built non-incremental; shares of 29.12 G
and 27.26 G turned back into instructions):

| Symbol (self) | Before | After | Change |
| --- | ---: | ---: | ---: |
| `Vec<u8>` collect of `rchunks_exact(row).flatten().copied()` (the bottom-up flip in `Sprite::from_container`) | 1,864 M | 818 M | -1,046 M |
| `oag_texture::gtf::decode::level` | 1,503 M | 949 M | -554 M |
| everything else, small items (`<[usize; 16]>::try_map` -90 M, `inflate_fast` -39 M, ...) | | | about -270 M |

Inclusive, `Sprite::from_gtf` went from 3,095 M (10.6 %) to 1,358 M (5.0 %) and
`listed_particle_effect` from 3,483 M to 1,625 M. `inflate` barely moved (-39 M): a sprite's file
is small beside the circuit's, so the saving is decode work, not inflate.

**What is left in the new profile** (of 27.26 G, inclusive unless marked self): inflate 19.2 %
(self `inflate_fast_help_avx2` 16.6 %); pipeline creation 22.6 % (`process_overrides` 16.3 %,
SPIR-V write 5.4 %, `naga` validation 9.3 %); race music MP3 decode 8.0 %; sound banks 7.8 %;
the pad models 5.8 %; `gtf::decode::level` 5.8 %; texture upload 4.8 % (self `mip_chain` 4.3 %);
the distinct sprites, still `Sprite::from_gtf` 5.0 %, of which the row flip alone is 818 M self
(3.0 %): a byte-wise `flatten().copied().collect()` where a copy of whole rows would do.

**The 27.55 G against 29.10 G.** The same code reads higher on this machine today. Built and
measured here on the Ninth round's own commits (HD Fury Vineta K, `--ticks 1`, three runs each,
spread under 20 M): `3788977c2` (the Ninth round's "before") 35.55 G against its recorded 33.86 G
(+5.0 %), `31e3810ac` (its final build) 29.12 G against 27.55 G (+5.7 %), the merge `40ce19e54`
29.11 G and the early-reads merge `d31d6bccc` 29.12 G, so no commit since the Ninth round moved the
launch. Not the cause, each measured: an incremental against a non-incremental release build (both
29.11 G), the official mods (an empty `OAG_MODS` reads 28.89 G, -0.2 G), a cold against a warm
scratch profile (29.11 G both), a package update (`mesa`, `vulkan-radeon` last upgraded on
2026-11-23). The offset is the same on both ends, so every before/after pair in a session
compares, and the cause stays open: the Ninth round's machine state is not recoverable.

**Heap.** `heaptrack` on the same two builds (HD Fury Vineta K, `--ticks 1`, memory cap 16 GiB):
peak heap 1.01 G to 940.8 M (-70 MB, the `/usr/bin/time` peak RSS fell 66 MB), allocation calls
8,131,265 to 8,130,253, temporary allocations 1,154,708 to 1,154,098, leaked 46.87 M both. So the
memo removes about a thousand allocation calls and 70 MB held at the peak, and adds
none. The peak's call sites were not attributed to a function: the 70 MB is more than the sprites
the effects hold twice (the four 1024x1024 plasma rings are 16 MiB), and which other copies it is
was not read off the tree. The RSS numbers above are what the table rests on.

**Why it is safe.** The memo answers with the decode of exactly the entry asked for. The 1-tick
screenshots of the six titles compare equal (`cmp`), and so do HD Vineta K frames at 300 ticks
(`--autopilot`) and 900 ticks (`--autopilot --give rocket`). The loader report differs only in the
read and inflate counts of the stages. No audio path changed. No simulation crate changed.

**What is left**: the `race-pads` thread's own reads, the pipelines, the race music.

### Twelfth round (2026-12-02): a second race reuses the first's pipelines and decoded entries

**Question.** A second race after a first, in one session, at least 30 % faster from confirm to
the first race frame on Pulse PSP and HD Fury, in three cases: the same circuit in another
mode, another circuit with the same ship, the same circuit with another ship. Pixels identical,
peak RSS within the budget, the first race no slower, the simulation untouched.

**Method.** Frame-pointer release builds of main (`7b69ade4c`) and of the change, one process
per run racing twice down the player's path (`--drive`: RACEBOX, LAUNCH RACE, the circuit, a
1.5 s dwell on Ship Select so the read-ahead store gets the window a player gives it
(`wait 1500`), 30 ticks of race, pause, QUIT RACE, then the second race), `--no-audio
--no-intro`, a scratch profile. Pulse: `16_Track` then `03_Track`, Assegai then Qirex. HD:
Anulpha Pass reversed then Sebenco Climb reversed, Assegai then Qirex. Wall is the `race load
(menus)` line (`load_trace`, confirm to the race-build landing). Instructions per thread:
`perf record -e instructions:u -c 2000000 --user-callchains --call-graph fp`, grouped by
thread id (the second race's `race-load` and `race-build` are the later threads of each name).

**What a second race did again.** Everything. Before the change race 2 cost what race 1 did
in every case (Pulse 6.8 to 7.5 G on its critical path, `race-load` then `race-build`; HD 14.9
to 16.7 G). `race-build` was 83 % (Pulse) and 68 % (HD) `create_render_pipeline` (naga's
override processing, revalidation and SPIR-V writing, 98 % of it from
`oag_mesh::mesh_render::pipeline_cache`). HD's `race-load` was inflate 35 to 41 %, RCS model
decode 15 to 23 %, GTF decode 18 %; Pulse's was CHD hunk decode, `.vex` decode and the
simulation's setup. A whole HD race reads 220 MiB inflated, Pulse 4 MiB (its cost is the
CHD), Omega 2.17 GB stored uncompressed.

**The cut.** Both kept stores of [Memory](memory.md), "Kept across races": the race scene's
pipeline cache starts from the pipelines the last race built on the device
(`Gpu::race_pipelines`), and a race load answers an entry whose read costs a decode from
`oag_assets::kept_reads` before it reads the archive. The budget is derived from the memory the machine
reports (512 MiB here).

Race 2's critical path (`race-load` + `race-build`), instructions:

| Case | Before | After | Change |
| --- | ---: | ---: | ---: |
| Pulse, same circuit, other mode | 6.80 G | 2.08 G | **-69 %** |
| Pulse, other circuit | 7.52 G | 2.02 G | **-73 %** |
| Pulse, same circuit, other ship | 6.81 G | 1.88 G | **-72 %** |
| HD, same circuit, other mode | 16.71 G | 8.69 G | **-48 %** |
| HD, other circuit | 14.89 G | 9.94 G | **-33 %** |
| HD, same circuit, other ship | 16.36 G | 8.54 G | **-48 %** |

Race 2's wall, median of four interleaved pairs at load 5 to 22 (three earlier pairs at load 20
to 55 are left out; 17 of their 18 pairs ordered the same way, the exception HD other ship's
first, 2,768 before against 3,010 ms after):

| Case | Before | After | Change |
| --- | ---: | ---: | ---: |
| Pulse, other mode | 650 ms | 234 ms | **-64 %** |
| Pulse, other circuit | 738 ms | 236 ms | **-68 %** |
| Pulse, other ship | 660 ms | 239 ms | **-64 %** |
| HD, other mode | 1,612 ms | 914 ms | **-43 %** |
| HD, other circuit | 1,453 ms | 1,056 ms | **-27 %** |
| HD, other ship | 1,646 ms | 917 ms | **-44 %** |

HD on another circuit misses 30 %: the circuit's model, textures and pads are not in the store
(25 of its 552 pipeline asks are new too), only the liveries, effects, HUD and the shared
pipelines are. What is left of an HD second race on the same circuit is RCS and GTF decode
(34 and 27 % of `race-load`) and the texture mip chains (half of `race-build`): decoded
pictures and models are not kept (the maintainer chose the byte store over a decoded one).

**The first race.** Instructions unchanged (Pulse 6.65 to 6.78 G against 6.76 to 6.81; HD
15.42 to 16.19 against 15.96 to 16.27). Wall: Pulse 655 against 654 ms (median of 12), HD
**1,658 against 1,603 ms (+3.4 %)**: the store's copies of about 190 MB land in fresh pages,
about 40,000 more minor faults and 0.03 to 0.11 s more system time
(`/usr/bin/time` `%R`/`%S`, three pairs of a one-race run), which a user-mode instruction
count does not see.

**The first race, filled off the path (same day).** The store is no longer filled by copying
each entry as the load reads it: the load names the entries, and a worker reads them again as
the race is left for the menus (`race_cache::between_races` from `Session::leave_race`;
[Memory](memory.md), "Kept across races"). HD Fury, default circuit, one-race runs, 12
interleaved pairs at load 6.8 to 15.3, `/usr/bin/time -f %M:%R:%S:%U`:

| Build | `race load (menus)` median | Minor faults | Peak RSS | sys |
| --- | ---: | ---: | ---: | ---: |
| Before the cache | 1,567.8 ms | 180,671 | 1,034,630 KiB | 0.46 s |
| Copy as read | 1,821 ms (load 17, 6 pairs) | 235,104 (load 35) | 1,256,768 KiB | |
| Filled on leaving | 1,579.0 ms | 181,407 | 1,035,736 KiB | 0.46 s |

The paired difference against before the cache is +0.7 ms (median of the 12 pairs, -113 to
+55): within noise. The copy-as-read build was measured at load 17 to 35 only, where walls
are noise; its 42,000 extra faults (+22 %) are what the fill moved off the path. The fill
itself: 869 entries, 194 MB in about 450 ms on its own thread, before the menus are
navigated. Race 2 after it, four interleaved pairs at load 5.4 to 9.1:

| Case | Before | After | Change |
| --- | ---: | ---: | ---: |
| Pulse PSP, other mode | 787 ms | 287 ms | -63 % |
| Pulse PSP, other circuit | 781 ms | 292 ms | -63 % |
| Pulse PSP, other ship | 739 ms | 283 ms | -62 % |
| HD Fury, other mode | 1,693 ms | 996 ms | -41 % |
| HD Fury, other circuit | 1,661 ms | 1,146 ms | -31 % |
| HD Fury, other ship | 1,715 ms | 989 ms | -42 % |

On HD's same circuit race 2 read 834 entries (153.7 MiB) from the store and 123 from the
disc (an `oag_assets=trace` run). Seeded race-2 frames (`--seed 7`) are pixel-identical to the
build before the cache and state hashes equal in four cases (HD other mode and other ship,
Pulse other mode and other circuit).

A first trigger, the first frame with no race on the stage stack, fired during the race's
own load: a race's loading screen is not a race stage. The frame times of a race with a fill
running during it were not measured (on Xvfb a frame costs about 100 ms of software present,
and `--race` takes the headless load path, which never fills); the fill on leaving keeps the
store unchanged while a race loads, runs or pauses instead.

**Peak RSS** of the two-race process (median of 12): Pulse 336 to 351 MB, HD 1,169 to 1,407 MB,
the store's 190 MiB plus the pipelines, inside the 512 MiB budget. A pipeline holds about
71 KiB resident ([Memory](memory.md), "Kept across races").

**Why it is safe.** A kept pipeline is the one the same `Key` built (`pipeline_cache`, whose
key carries every descriptor input and constant), on the same device; a kept entry is the
bytes the same archive's same entry decoded to. With `--seed 7` the second race's state hash at
tick 30 and its frame are identical before and after in four cases (Pulse other mode, other
circuit; HD other mode, other ship); unseeded runs draw a random field, so their frames are not
comparable. `race_load_read_memo_ground_truth::a_second_race_load_reads_what_the_first_decoded_from_the_kept_entries`
loads Pulse twice in one process and requires the same loader report.
`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` prints the
same twelve of twelve `clean lap ... laps 4 respawns 0` lines before and after. No simulation
crate changed.

**Outside the claim.** The picker's distance worker (`circuit-lengths`) re-decodes every
circuit each time the picker opens: 3.4 G, 10 % of a Pulse two-race process, not on the
confirm-to-frame path.

### Thirteenth round (2026-12-02): the grid's hulls before LAUNCH, and what Ship Select costs

**Question** (maintainer): at Track Select, read the ships Ship Select and the race will want, the
preselected team first. Acceptance: Ship Select's open and its team steps faster, the race's
`livery and grid` stage shorter, pixels and state hash unchanged.

**Ship Select's open is already free.** `session::opening_reads` reads the screen's first picture
on a worker while the menus run, and the screen opens on it (`Ship opens on a read that has
landed`, both titles; the new `Ship preview N landed X ms after it was asked` line prints 0.0 ms).
Nothing at Track Select's confirm can shorten it.

**A team step is bounded by the frame, not by the read.** The preview worker's own read (the new
`Ship preview N: the worker's read took` line) is 2.6 to 3.8 ms on Pulse PSP and 19 to 28 ms on
HD Fury, three runs each at load 15 to 22; the picture lands on the frame after the read, 17 ms on
PSP (one 60 Hz frame) and 67 ms on HD (one headless software frame). The Ship Select preview does
not read the entries the race does either: HD's preview reads `Data\Ships\Feisar\ship.rcsmodel`, the
race `Feisar_c1\Ship.rcsmodel` (its variant), and a taken entry leaves the store, so a preview that
took from it could cost the race its entry. Preview and race share no decode on either title, and
the preview reads each team's `ship.vex` and `ship.rcsmodel` twice (the front end's handle keeps
no memo), about 2.5 ms of an HD step's 19 to 28. A decoded neighbour cache could take an HD step from
two frames to one at 60 Hz, 17 ms; that is not built here.

**What the race reads.** HD's `livery and grid` is 130 to 160 ms on `race-load`, 214 reads and
38 MiB inflated; the hull `Ship.rcsmodel` of the eight teams is 6.2 MiB inflated (0.2 ms source,
1.5 ms inflate each) and the rest is RCS and GTF decode, which a byte store does not touch (the
Tenth round's finding for the circuit holds for the ship). On Pulse PSP the hull `.vex` files are
read in `assemble sim setup` (the Plasma's muzzle, `muzzle::per_slot`), 7.7 ms of its 8 reads, and
`livery and grid` is 10 ms.

**The cut** (`oag_raceplay::load::prefetch::hulls`). After the circuit's entries the prefetch
thread reads the grid's hulls through the race's own entry function (`muzzle::hull_entry`, which
is `ShipPaths::hull_entry_name` with the player's hull variant and the circuit's forced hull): the
team Ship Select opened on first, then the other teams in the title's order, with the variant
family applied (`family::pool`, `family::follow_player`). The field is the player's team and every
other team once, so the set is fixed by the player's team and only the slot order is seeded (it
stays in the load). It reads the `.rcsmodel` beside a hull whose file points outside itself. It
stops when the store has less than 2 MiB of its 48 MiB left (the circuit's entries were read first
and keep their room), and it is not run for a race with a craft source of its own or when the
cross-load store holds entries already (a second race). A team the player then leaves on Ship
Select leaves its hulls untaken; they are dropped with the store.

**Measured**, release build, `--drive` through the menus, 1.5 s dwell on Ship Select, one fresh
profile per run, `base` the binary one commit earlier (instrumentation only) against `new`, 12
interleaved pairs, medians:

| Title | Load | `livery and grid` | `assemble sim setup` | `race load (menus)` wall | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pulse PSP | 15.7 | 9.9 to 9.3 ms | **7.7 to 0.2 ms** | 739 to 712 ms (spreads 680 to 818 and 677 to 928) | 308 to 308 MiB |
| HD Fury | 9.6 | **129.5 to 115.8 ms** (source 11.8 to 9.7) | 0.6 to 0.3 ms | 1,612 to 1,614 ms | 1,042 to 1,049 MiB |

The stage cuts are 8 ms (PSP) and 14 ms (HD) of `race-load`, which runs serially, so the wall should
drop by as much: 1.1 % and 0.9 %, and the walls spread 40 to 250 ms, so the walls above do not
resolve it (a second set at load 32 gave HD 2,216 to 1,818 ms, which is load, not the change). The
work moved: the prefetch thread executes about 160 M more user instructions (`perf record -e
instructions:u`, `race-prefetch` 938 to 1,100 M) and the load takes 8 hulls (HD 2.9 MiB stored,
6.2 MiB inflated fewer in the stage; 20 of 24 held entries taken). Per-thread instruction counts of
`race-load` do not resolve 110 M either: the same binary varied 7.5 to 8.0 G between runs.

**Why it is safe.** Race state hashes are identical tick by tick (62 race ticks, PSP and HD) with
the read-ahead, without it (`OAG_NO_READ_AHEAD=1`) and on the base binary, and the frame after 60
ticks is pixel for pixel equal (PNG data) in all three on both titles. The dwell test now asserts
the load took the circuit and eight hulls (`drive_ground_truth::read_ahead::a_pause_on_ship_select_hands_the_circuit_to_the_load_and_changes_nothing_it_reads`:
state hashes and the memo line equal); with the hull call removed it fails on `1 entries, 4987
KiB`. `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` is quoted
in the lane's report.

**Open.** The livery's other entries (shield, wreck, absorb, flare, locators) are 0.1 to 0.7 ms
each and are not read ahead; the decode behind them is. A decoded preview for the neighbouring
teams, and a decode of the hulls on the prefetch thread (HD 100+ ms of RCS and GTF decode in
`livery and grid`), are the levers that would move the numbers above. The second race's
skip is read off `kept_reads::stats()` and untimed. The Deck is unmeasured.

## Reproducing

The scripts that produced every table are under the lane's scratch directory
and not committed; the commands are the `--race --screenshot` and
`--screenshot` runs above, three times each, with `XDG_*` pointed at a
scratch profile.
