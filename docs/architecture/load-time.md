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
`main` at a59ff2e09 and this change, each run from `/tmp` against the Deck's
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

**To try a smaller device:** `OAG_MAX_TEXTURE_SIDE=<n>` makes the device with `max_texture_dimension_2d` at most `n` (`oag_mesh_render::mesh_render::required_limits`), so a Steam Deck's 16,384 or a phone's 8,192 is a desktop run away. Unset changes nothing.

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
  across its drawables (`oag_mesh_render::mesh_render::pipeline_cache`), so what is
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
ticks of autopilot (`oag_mesh_render::mesh_render::pipeline_cache`'s scope, a counter at each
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

**Designs left open** (both break the approved invariant, "the blob is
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
  load's is open on (`oag_mesh_render::mesh_render::current_texture_sink`), so the textures go up as they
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

**The speed plans are one stage, `speed plans`** (the field's plan, the other
hulls' and the routes', `learn_speed_plans`). Where they are learned ahead they
run on a `speed-plans` thread, listed as concurrent. That thread takes its trace
from the thread that starts it (`load_trace::handoff`), not by joining on its own:
on a menu launch it is often started in the load's last statements, before it has
run at all. The table is then printed when the thread ends, with the wall clock
still stopped at `finish`, so its row can start at or run past the wall. A race
that learns them on the first tick instead (a `--race` capture) shows the stage
nested in the phase that ticked, on `main`. A race nothing reads plans in has no
row: the default original driver learns none, on a circuit with a fork either.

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
  run beside the load (`race-music`, `speed-plans`) are listed under "concurrent"
  and are not in it. What is left is the poll between `race-load` finishing and the frame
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
  `drive_ground_truth::load_trace` fails when `race-build` or the `speed plans`
  row stops reporting.

Pulse PSP, the player's path (`--drive` above), measured 2026-12-02 on the
branch that added the helper (`2949b8ace`, release build), the development desktop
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

#### The ship's reads: a negative result (2026-12-02)

**Question**: at Track Select, prefetch the ships Ship Select and the race will want,
the preselected team first. Measured and dropped: a byte read-ahead of the ships cannot pay.

**Ship Select's open is already free.** `session::opening_reads` reads the screen's first picture
on a worker while the menus run (`Ship opens on a read that has landed`, Pulse PSP and HD Fury;
a debug line timing a preview from request to landing printed 0.0 ms). A team step is bounded by
the frame, not the read: the preview worker's read was 2.6 to 3.8 ms on PSP and 19 to 28 ms on
HD (three runs, load 15 to 22), and the picture landed one frame later (17 ms PSP, 67 ms HD
headless).

**The preview and the race read different entries.** HD's preview reads
`Data\Ships\Feisar\ship.rcsmodel` (the base livery), the race `Feisar_c1\Ship.rcsmodel`; a taken
read-ahead entry leaves the store, so a preview taking from it could cost the race its entry. They
share no decode on either title. The preview reads each team's `ship.vex` and `ship.rcsmodel`
twice (the front end's handle keeps no memo), about 2.5 ms of an HD step.

**The race's ship reads split into bytes and decode.** HD's `livery and grid` is 130 to 160 ms on
`race-load` (214 reads, 38 MiB inflated). What a byte store reaches is the source and inflate: the
eight hull `Ship.rcsmodel` files are 6.2 MiB inflated, 0.2 ms source and 1.5 ms inflate each, and
the Ships-path reads in the stage sum to about 3 ms source and 19 ms inflate. The other ~140 ms is
RCS and GTF decode after `read_name`, which no byte store touches (the Tenth round's finding for
the circuit holds for the ship). On PSP `livery and grid` is 10 ms (5 ms in the source) and the
hull `.vex` files are read in `assemble sim setup` (7.7 ms, `muzzle::per_slot`). So the ceiling is
about 22 ms of a 1.8 s HD load and about 8 ms of 0.7 s on PSP; only a decoded-asset prefetch could
reach the rest, and a decoded cache was declined for the cross-load store.

**A prototype, dropped.** It read the grid's hulls (the player's team first, then the field, by the
race's own `hull_entry_name`) after the circuit's entries, under the store's cap. Twelve interleaved
pairs, 1.5 s dwell, medians: PSP `assemble sim setup` 7.7 to 0.2 ms, `livery and grid` 9.9 to 9.3 ms;
HD `livery and grid` 129.5 to 115.8 ms; `race load (menus)` wall PSP 739 to 712 ms and HD 1,612 to
1,614 ms, inside spreads of 40 to 250 ms. The work moved to the prefetch thread (about +160 M user
instructions); state hashes and the frame after 60 ticks were identical. Per-thread instruction
counts do not resolve it either (`race-load` varied 7.5 to 8.0 G on one binary). Not kept: 1 % of
wall for a second reader.

**Reproducing.** `RUST_LOG=warn,oag=debug,oag_assets=trace` on the Tenth round's drive line; the
`load stage: livery and grid` line and the `load read:` lines of the race-load thread give the split.

### The next leg's circuit (2026-12-02)

A tournament leg loads straight from the finished leg's end screens (NEXT RACE), with no Track
Select in between, so the Tenth round's read-ahead never ran for it: the leg's `track.vex` was read
from the disc inside the load. `Session::build_endrace` now starts the same
`oag_raceplay::Prefetch` for the next leg's circuit (`Progress::next_track`, the run's own options)
on the frame the end screens are built, beside the cross-load store's fill
(`race_cache::between_races`). The two read different things and coexist: the store's fill re-reads
what the finished leg's load named, the read-ahead reads what the next circuit fixes. A load that
starts first stops both (the store's load counter, `Prefetch::attach`), and what the read-ahead had
read stays for the load. It is dropped when the player leaves the race (`Session::leave_race`) and
by `OAG_NO_READ_AHEAD=1`. A leg that names the same circuit again reads `track.vex` twice (the
fill's copy is not consulted first); a real tournament never does.

**Measured.** Pulse PSP, a two-leg mod campaign (`03_Track`, `16_Track`, one lap, `--autopilot`),
release build, the end menu held 1.5 s before NEXT RACE, the second leg's load, `RUST_LOG=warn,oag=debug`,
same binary with and without `OAG_NO_READ_AHEAD=1`, 26 interleaved pairs at load average 15 to 52
(other lanes' builds), no state shared between runs (a fresh profile each):

| Second leg | Without | With |
| --- | ---: | ---: |
| `track inputs` stage (`race-load`), 12 pairs | 66 ms (62-244) | **2.9 ms (1.3-20)**, 1 entry taken, 4,987 KiB |
| confirm to first race frame, all 26 pairs | 373 ms (329-1,126) | 307 ms (271-1,465); the paired difference's median is -50 ms, faster in 17 of 26 pairs |
| confirm to first race frame, the 13 pairs where both runs stayed under 500 ms | 357 ms (329-394) | **296 ms (280-321), -64 ms (-18 %)**, faster in 13 of 13 |

The ranges of the quiet pairs do not overlap; the all-pairs ranges do, because a burst of another
process's load (900 to 1,450 ms on either arm) lands on whichever run is under it, so the paired
difference is the fair figure. The saving is the disc read the Tenth round measured on PSP (60 ms);
`track model` and `sky and pad models` did not move.

**The end screens' frame time is unchanged.** `--drive` draws no window frame (`presented=false` on
all of them, also on Xvfb), so what it measures is the frame thread's own work per frame
(`Session::frame`: ticks, the end flow, `build_endrace`), timed by a throwaway line after `draw`
(not kept): 20 interleaved pairs, about 407 frames per run, medians and ranges of a run's values:

| Frame-thread busy time | Without | With |
| --- | ---: | ---: |
| the frame `build_endrace` runs on | 2.14 ms (1.65-26.1) | 2.16 ms (1.72-27.8) |
| mean of frames 2 to 30 | 0.105 ms (0.084-1.54) | 0.110 ms (0.089-0.88) |
| mean of frames 2 to end | 0.119 ms | 0.121 ms |
| p99 of a run | 0.350 ms | 0.321 ms |

The trigger itself is 24 us on the frame thread (21 to 26, six runs, timed around
`start_next_leg_read_ahead`): a thread spawn and an options clone. The read runs on the
`race-prefetch` thread for 70 to 190 ms and touches no GPU resource. The dev overlay shows it: a
`LOADING` row `race-prefetch  read ahead: the circuit` with its size on the frame the end screens
open, and `PREFETCH 4.9 MB` for as long as the end menu is up (screenshots of one run; the first is
the finish frame, the second the end menu).

**HD/Fury** reaches the same flow through a mod campaign whose cell is a Tournament (the disc's own
campaign has none, and the original's `ER_NEXT_RACE` row is read on the end menu all the same:
`docs/formats/hd-endrace-screens.md`). A two-leg one-lap campaign (`16_Track`, `09_Track`),
`hdfury-ps3-eu-dec.iso`, release build, 16 interleaved pairs at load average 44 to 85 (the machine was
never quiet while this was measured): the read-ahead reads 4 entries, 48,768 KiB in 228 ms and the
load takes all 4; `track geometry read` on `race-load` goes from 72 ms (61-80) to 0 (8 pairs, load 54
to 64). **The wall is inconclusive**: confirm to first race frame 3,161 ms (2,299-12,349) without,
3,137 ms (2,165-7,986) with, the paired difference's median +156 ms, faster in 7 of 16 pairs. The
Tenth round found the same on HD (the circuit's cost is inflate and texture decode, not the disc), so
the next leg gains what one disc read is worth and nothing a quiet machine would show beyond it. The
frame thread's busy time on the end screens (the table above, 16 pairs, about 200 frames each): the
build frame 1.73 ms (0.93-13.9) without, 2.06 ms (0.98-15.7) with; the mean of frames 2 to end 0.53
and 0.62 ms; p99 of a run 4.7 and 4.5 ms: inside the spread. Not measured: peak RSS on HD (the
Tenth round: +1.6 %).

**Not reached.** Omega: no tournament run was tried. Pure has no EndRace flow between legs: a press on
the finished race goes straight to the next leg (`Session::frame`, `advance_tournament_leg`),
`build_endrace` never reaches the trigger, and its leg still loads from the disc. 2048's touch flow
returns from `build_endrace` before it. Pulse PS2 runs the same code and was not timed.

**Reproducing.** The test `a_tournaments_next_leg_reads_what_the_finished_leg_left_in_the_race_cache`
(`drive_ground_truth::tournament`) checks the read and the take; reverting the call in
`build_endrace` turns it red. The timing: the Tenth round's drive line with a mod campaign of two
circuits, `until endrace_options=ER_NEXT_RACE; wait 1500; press cross`, `draw` after each
`until stage=race`, the second `race load: confirm to first race frame` line.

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
that has no load to join takes `load_trace::watch()` (the menus' `menu-source`
worker does), which shows on the overlay and never enters a trace table. What the log prints is
unchanged.

On Pulse PSP EU the loading screen shows `race-load` through `open sources` to `cockpit, intro
and clouds`, `race-banks` (`sound banks: read`, with its megabytes) beside it for a few frames,
then `race-build` on `scene: sky, track shine, caustics`, where the shader compile sits. `race-build` is
spawned when `race-load` lands, so those two never share a frame. The pause menu's foliage
build (below, "Foliage pipelines at the switch to depth") runs on a `foliage` worker and shows
as `foliage pipelines` while it compiles. Speed plans being learned ahead show as
`speed-plans  speed plans`: beside `race-build` on a circuit with a fork
(Pulse PSP EU `07_Track`), after the build lands where only this project's driver reads them.
Work done on the frame thread itself cannot appear,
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

**Baseline** on main at the start of the round (6edcab6ff; wall clock and peak RSS from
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

- `SwapConflicts::find` (`oag_mesh::pvs`) on one sorted `Vec` of every indexed position instead
  of a `BTreeMap`: 9.519 G to 9.589 G (+0.7 %), reverted. The pass there now keeps one sorted list
  per section, fed each vertex once per draw (2026-12-25): it holds 1.8 MB at most (2.1 MB for the
  map) on the Pulse and Pure circuits and takes about a quarter less time than the map did
  (`pvs_placement_ground_truth`).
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

**Where it went** (main at fe91c7756, of 33.86 G): inflate 24 %, of which 165 MB of the 378 MB a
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
under a sink holds a view and no texels (`texture_offer::without_scope`'s caller reads texels). A second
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

**Method.** As the Ninth round: frame-pointer release build of main (`eab83ace1`) and of the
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
spread under 20 M): `fe91c7756` (the Ninth round's "before") 35.55 G against its recorded 33.86 G
(+5.0 %), `5ed422dcb` (its final build) 29.12 G against 27.55 G (+5.7 %), the merge `eab83ace1`
29.11 G and the early-reads merge `8bc77108a` 29.12 G, so no commit since the Ninth round moved the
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

**The row flip, cut (2026-12-03).** `oag_texture::decode::Picture::into_top_down_rgba` turns a
bottom-up picture by copying whole rows, and both byte-iterator flips use it: the particle sprite's
(`Sprite::from_container`) and the HUD sheet's (`oag_hud::sprite`, a second instance the same
profile showed). Both run only while a race or a screen loads (`oag_raceplay::assets`' effects loop,
`Sheet::build*`), so no frame time moves. HD Fury Vineta K, `--ticks 1`, frame-pointer
non-incremental release builds of main (`b04af7076`) and of the change, scratch `XDG_*`, five
interleaved `perf stat -e instructions:u` pairs after a discarded first pair, load 6 at the start
and 4 at the end:

| | Before | After |
| --- | ---: | ---: |
| Whole launch, median | 25,541 M | **24,595 M (-945 M, -3.7 %)** |
| The two `flatten().copied()` collects, self (`perf record`) | 810 M + 132 M | 0 |
| `Sprite::from_gtf`, inclusive | 1,352 M | 528 M |
| `Sheet::build_replaced`, inclusive | 227 M | 91 M |

Spread of the five runs was 13 M and 9 M. A `rep movsb` copy retires as few instructions, so the
count flatters a copy; timed around its loop alone, a standalone `rustc -C opt-level=3` program
of the two bodies turned a 1024x1024 picture in 3.5 to 5.5 ms by bytes and 0.13 to 0.25 ms by rows
(200 turns a run, five runs each, load 47). The 1-tick screenshot and the 300 and 900 tick
`--autopilot` ones (the last with `--give rocket`) have the same pixels and state hash on both
builds, and the HD main menu (`--menu-page main`) the same pixels; the race PNG files differ only
in the build commit their metadata names. No audio path or simulation crate changed.

Not converted: Omega's `boot::sprites::bottom_up_rows`, a per-texel `flat_map` over its eight small
bottom-up front-end `.gnf`, is 2.7 M of 8,946 M (0.03 %) in a `--menu-page main` profile of Omega.

This baseline (25.54 G) is 1.7 G under the 27.26 G above, and why was not measured. Settle it by building the
Eleventh round's merge beside main and comparing their `perf record` symbols.

### Twelfth round (2026-12-02): a second race reuses the first's pipelines and decoded entries

**Question.** A second race after a first, in one session, at least 30 % faster from confirm to
the first race frame on Pulse PSP and HD Fury, in three cases: the same circuit in another
mode, another circuit with the same ship, the same circuit with another ship. Pixels identical,
peak RSS within the budget, the first race no slower, the simulation untouched.

**Method.** Frame-pointer release builds of main (`685ba82df`) and of the change, one process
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
`oag_mesh_render::mesh_render::pipeline_cache`). HD's `race-load` was inflate 35 to 41 %, RCS model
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
pictures and models are not kept (the byte store was chosen over a decoded one).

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

### Thirteenth round (2026-12-03): a cold first race is the driver's compile; uniforms would cost frame time

**Question** (the per-track drawable, the shadow maps and the targets each take
seconds on a cold Steam Deck; measure first, and run-time performance ranks over load time): for a first race
with an empty driver shader cache, how many pipelines does each `race-build` step create, how
many distinct shader binaries reach the driver, what does it cost cold, which override constants
vary per track, what would turning the per-material constants into uniforms save, and what do
those constants buy per frame? **Result: the cold race-build is 86 to 87 % the driver's own
compile (thread CPU time inside `vkCreateGraphicsPipelines`); the constants are worth keeping
(one of them as a uniform costs 46 to 72 % of the race pass's GPU time and does not make a cold
launch cheaper on HD); creating the pipelines on several threads is the cut, estimated at
-65 % of a cold race-build for four threads; a persisted pipeline cache adds nothing on
a machine whose driver already keeps one.** No product code changed.

**Method.** A release build of main (`c20954413`, built once, `debug = 1`), the development
desktop (24 hardware threads, RX 7800 XT, RADV NAVI32, Mesa 26.3.1), the headless `--drive` route
of the Fourth round (RACEBOX, LAUNCH RACE, circuit, Ship Select, 30 ticks, `--seed 7 --no-audio
--no-effects --no-intro`, no mods, a scratch profile). **Cold** is a fresh `MESA_SHADER_CACHE_DIR`
per process with the disk cache on (a player's first launch); **warm driver** is a second process on
that directory. What the driver is handed is read by a Vulkan layer (`scripts/vk-census/`,
`vk_census.c`): it logs every `vkCreateShaderModule` (the SPIR-V's hash) and every
`vkCreateGraphicsPipelines` and `vkCreateComputePipelines` (the hashes of the modules, the wall
time and the calling thread's CPU time), with the thread's name. The SPIR-V it sees is what naga
wrote **after** it resolved the override constants, so two pipelines built from different
constants are two modules there. The steps are the `race-build` stages of the load trace
(`Reading a load from the log`): the events a thread logs between two `load stage:` lines belong
to the stage the second line closes (`census.py steps`). The mesh pipeline requests and their
constants come from a throwaway patch (`census-asks.patch`, not merged), which also marks each
phase in the stream. The tables are three runs each at load 6 to 8, `[min..max]`; runs at load 20
to 70 (the first matrix of the lane) give the same counts and the same instructions, and stage
times 1.1 to 2 times longer with a spread of 1.5 to 4. User instructions are the load-independent
figure; the driver's thread CPU time inflates 1.1 to 2 times under load too (Pulse's cold race-build
driver CPU was 8.8 s [6.0..10.7] at load 29 to 69 and 5.4 s at load 6 to 8), which is why the tables are the
quiet runs. The whole-process instruction counts include the layer's and the patch's own work (negligible)
and are not comparable with the launch counts of the earlier rounds (another path and length).

**Pulse PSP, per step, cold** (`16_Track`; `03_Track` is the same in every count and its stage
times are within the spread):

| Step (stage) | Stage ms | Pipelines | SPIR-V modules | Driver CPU ms |
| --- | ---: | ---: | ---: | ---: |
| targets and shadow maps | 4 [4..4] | 4 | 4 | 3 |
| sky, track shine, caustics | 571 [536..580] | 5 | 4 | 502 |
| track drawable | 2,665 [2,632..2,692] | 32 | 11 | 2,390 |
| craft | 1,062 [980..1,079] | 11 | 6 | 951 |
| collision, pads, gantry | 450 [445..487] | 4 | 5 | 406 |
| shields, wrecks, plumes | 824 [770..830] | 9 | 5 | 716 |
| weapon models | 286 [268..305] | 2 | 3 | 245 |
| exhaust, sparks, beams, shadow, post | 52 [51..53] | 23 | 31 | 37 |
| scene attachments | 249 [234..269] | 18 | 10 | 162 |
| **race-build** | **6,167 [6,026..6,280]** | **108** | **73** | **5,382 [5,262..5,480]** |
| the same, warm driver | 723 [721..726] | 108 | 73 | 11 |

The whole 30-tick process: 53.25 G user instructions cold, 16.63 G warm (spread 0.01 G), user time
8.7 s against 1.8 s. 70 of the 108 pipelines are mesh pipelines (`mesh_render`'s scope), the other
38 are `oag-post`, `oag-fx` and `oag-render`'s; 73 distinct SPIR-V modules reach the driver for the
108. The main thread creates 1 pipeline on the first race frames, at 0.1 ms (HD: none). A further 19
pipelines (1.3 to 1.4 s cold driver CPU) are built by the front end's `menu-source` thread
while Ship Select is up, before LAUNCH is pressed (HD: 8 pipelines, 0.5 s).

**HD Fury, per step, cold** (`16_Track` Anulpha Pass reversed, the default; `01_Vineta_K`
reversed, one step left of it in the picker):

| Step (stage) | Anulpha ms | pipes | SPIR-V | driver CPU ms | Vineta K ms | pipes | driver CPU ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| targets and shadow maps | 74 [73..76] | 16 | 19 | 14 | **1,714 [1,649..1,762]** | **29** | **1,412** |
| sky, track shine, caustics | 368 [358..378] | 3 | 3 | 234 | 2 | 0 | 0 |
| track drawable | 3,646 [3,437..3,785] | 39 | 11 | 3,261 | 3,559 [3,551..3,697] | 42 | 3,141 |
| craft | 476 [472..492] | 5 | 3 | 409 | 458 [448..485] | 5 | 393 |
| collision, pads, gantry | 708 [692..728] | 5 | 5 | 604 | 681 [664..700] | 5 | 579 |
| shields, wrecks, plumes | 1,860 [1,824..1,933] | 15 | 13 | 1,702 | 1,807 [1,719..1,910] | 15 | 1,647 |
| weapon models | 1,612 [1,579..1,675] | 16 | 9 | 1,434 | 1,614 [1,494..1,623] | 16 | 1,436 |
| exhaust, sparks, beams, shadow, post | 63 [62..64] | 25 | 30 | 40 | 64 [63..68] | 25 | 41 |
| scene attachments | 36 [35..39] | 7 | 5 | 3 | 38 [37..39] | 7 | 3 |
| **race-build** | **8,922 [8,691..9,102]** | **131** | **91** | **7,716 [7,512..7,881]** | **9,926 [9,759..10,339]** | **144** | **8,576 [8,420..8,977]** |
| the same, warm driver | 1,122 [1,120..1,134] | 131 | 91 | 14 | 1,230 [1,191..1,260] | 144 | 17 |

Whole process: 77.10 G cold against 29.51 G warm (Anulpha), 85.38 G against 31.24 G (Vineta K).
Vineta K's sky step builds nothing because its glass pass, built in the first step, already asked for
those pipelines.

**The step called targets.** It creates pipelines and does compile where the circuit asks for them:
Pulse 4 pipelines in 4 ms and HD Anulpha 16 (the HD bloom chain) in 74 ms are nothing, but Vineta K
adds 13 mesh pipelines, those of `behind_glass::Target::build` (the glass pass of the tunnel),
and takes **1.7 s cold, 1.4 s of it the driver, 0.28 s warm**. A render target's size is not it: the step is
1.0 to 1.2 ms (Pulse) and 51 to 67 ms (HD Anulpha) at both 1920x1080 and 3840x2160
(`--race --screenshot --size`). The shadow map is one `Map::new` and costs nothing measurable here. What the Deck takes seconds
on is not measured (the Deck is the maintainer's); the desktop says the glass pass is the one step of the
five named that is a compile, and that the compile is the driver's.

**Where the cold time goes.** Driver CPU is 87 % (Pulse) and 86 % (HD, both circuits) of the
race-build; naga, wgpu's validation, the texture uploads and the rest are the 13 to 14 % that
a warm driver still pays (723 ms, 1,122 ms). The median pipeline costs 2 to 6 ms and the largest
148 ms (Pulse) and 212 ms (HD); the 35 most expensive pipelines hold 68 to 74 % of the driver time,
and 58 of 108 (Pulse), 77 of 131 (HD) cost under 10 ms. Every earlier lever of this page (the
Fourth to Sixth rounds' naga work, the `wgpu-hal` stage cache) acts on that 13 %. A second launch
on the same machine already gets the other 87 %: the warm driver rows are what Mesa's disk cache
gives, which is also what a persisted pipeline cache would give.

**Which constants vary** (every `CENSUS ask` of the four cold runs, from `mesh_render::build_with`,
`texlod::constants` and `specialise`):

| Constant | Comes from | Pulse `16_Track`, `03_Track` | HD Anulpha, Vineta K |
| --- | --- | --- | --- |
| `texlod_slope`, `texlod_bias`, `texlod_frame` | title: the PSP slope law, on a model with the disc's mip chains | one value each, same | not set |
| `aniso_max` | the player's anisotropy setting | 16, same | not set |
| `material_lod_bias` | title (HD's bias on its material textures) | not set | -1.5, same |
| `light_rig`, `rig_specular`, `zone_race`, `nova_prelit`, `lit_by_rig` | title and circuit lighting | one value each, same | same |
| `packed_out`, `packed_gamma`, `linear_out`, `encoded_out` | the scene target's output chain (title) | same | same |
| `glow_stamp`, `glow_program`, `stamp_colour_test`, `colour_is_light`, `absorb_shading`, `shield_shading`, `shield_lit` | per model flags the loader reads off the materials | same | same |
| `receives_shadow` | the caller (a role: 1 or 2) | {1, 2}, same | {1, 2}, same |
| `alpha_test_ref` | the model's materials (disc) | {0.0627, 0.498}, **same** | {0.5}, same |
| `flame_*` (7) | HD's flame material (disc) | not set | one set, same |
| `emissive_rows`, `second_read`, `tangents_present`, `nova_vertices`, `programs_present` | the model's vertices and emissive table (disc) | {0, 1} or one value, **same** | same |
| `rate_codes` | the model's emissive table (disc) | 1, same | 515, same |
| `program_codes` | the model's emissive table (disc) | 1, same | **2,147,487,819 against 2,147,618,819** |
| `slots_present` | the OR of every vertex's `slots` word (disc) | {2,147,483,864; 2,147,492,056; 4,278,190,296}, **same** | **8 values against 9** (two models' words differ: 2,147,484,377 and 2,147,484,413 against 2,147,483,865 and 2,147,484,409, and others) |

So **on Pulse the two circuits ask for the same pipelines in every constant**: nothing varies
per track, and `03_Track` after `16_Track` creates none (the Twelfth round's -63 %). On HD two
constants vary with the circuit, `slots_present` and `program_codes`, both read off the disc's
models, and Vineta K after Anulpha creates 44 new mesh pipelines (the census's key finds 40 distinct) in 4.6 s,
3.7 s of it the driver (the second race of one `--drive`, kept pipelines on). Inside one race the constants
that vary between pipelines are `slots_present` (3 values on Pulse, 8 to 9 on HD),
`alpha_test_ref` (2, Pulse), `emissive_rows`, `receives_shadow`.

**Counterfactual: the pipelines with constants as uniforms** (a count from the census: the
requests of each race build keyed on everything but the constants named; 70 and 83 are the mesh
pipelines the build creates today):

| Constants taken out of the key | Pulse race 1 | Pulse `03_Track` after | HD Anulpha race 1 | HD Vineta K after |
| --- | ---: | ---: | ---: | ---: |
| none (as built) | 70 | 0 new | 83 | 40 new |
| `slots_present` | 62 | 0 new | 83 | 40 new |
| `slots_present`, `emissive_rows`, `alpha_test_ref` (the per-material three) | 62 | 0 new | 77 | 40 new |
| every model-derived constant (the table above, less title and role) | 62 | 0 new | 66 | 4 new |

That is 8 of Pulse's 70 mesh pipelines (-11 %, 8 of 108 in all) and up to 17 of HD's 83 (-20 %, 17
of 131). A second circuit's new pipelines on HD go from 40 to 4. The
`slots_present` row was built and measured, below, and the count matched it (70 to 62).

**What the constants buy per frame.** A throwaway variant of the busiest mesh shader
(`shade.wesl`, the fragment path of the track, the craft and every weapon): `slots_present` becomes
a uniform, `emissives.extra.x`, a `u32` the model's emissive table carries (`Emissives::of` writes the
model's own OR into it), read where the override was (`in.slots = raw.slots & emissives.extra.x`), and
the override is no longer set on any pipeline. `x & present == x` for every vertex of the model, so
the picture must not change: the frame at 300 ticks (`--race --screenshot --ticks 300 --seed 7`) is
byte-identical on Pulse at 1920x1080 and 3840x2160, and on HD differs in one pixel of 2 M by one
8-bit step (the driver folds a float chain differently). `OAG_RENDER_GPU_BENCH=400`, one captured
tick, GPU timestamps, five interleaved pairs per cell on Pulse and four on HD, load 4 to 8, spread
under 2 us in every cell:

| Race pass GPU time, median | Constants (as built) | `slots_present` a uniform | Change |
| --- | ---: | ---: | ---: |
| Pulse 1920x1080 | 247.3 us [247.2..247.4] | 377.2 us [376.6..378.1] | **+52.5 %** |
| Pulse 3840x2160 | 632.0 us [630.0..633.4] | 1,090.2 us [1,089.0..1,091.0] | **+72.5 %** |
| HD Anulpha 1920x1080 | 668.8 us [666.4..670.7] | 981.6 us [979.4..985.4] | **+46.8 %** |
| HD Anulpha 3840x2160 | 1,650.4 us [1,649.2..1,653.0] | 2,402.7 us [2,397.0..2,404.3] | **+45.6 %** |

(HD 3840x2160's first uniform run had a p10 of 1,868 us, a clock-state dip; its median is the
2,397 us in the bracket.) The whole `Scene::render` GPU time, which includes passes nothing times, goes
550 to 689 us (Pulse 1080p), 941 to 1,424 us (Pulse 4K), 1,420 to 1,786 us (HD 1080p) and 2,614 to 3,447 us (HD 4K). This
agrees with the Deck measurement that put the specialisation in (`hires-gpu-levers.md`, Pulse's track solid pass 3.38 to 1.64 ms at
1080p) and says it does on a desktop GPU too. **One constant is a lower bound on the cost of
converting all of them**, and `slots_present` is the one that folds the most branches, so it is the
upper end of what one constant costs; the per-material three and the rest would each add some.

And the cold side of the same variant (the whole process, `perf stat -e instructions:u`, three
cold runs each, base and variant interleaved):

| Cold process, 30 ticks | As built | `slots_present` a uniform |
| --- | ---: | ---: |
| Pulse, user instructions | 53.29 G [53.29..53.29] | 48.01 G [47.98..48.13] (**-9.9 %**) |
| Pulse, mesh pipelines, all pipelines, SPIR-V | 70, 108, 73 | 62, 100, 68 |
| HD Anulpha, user instructions | 77.15 G [77.15..77.21] | 83.99 G [83.95..84.00] (**+8.9 %**) |
| HD Anulpha, mesh pipelines, all pipelines, SPIR-V | 83, 131, 91 | 83, 131, 91 |

On HD no pipeline merges (the count above said so) and every compile is of a bigger shader with
nothing folded, so a cold launch gets slower. On Pulse 8 pipelines go and the launch gets 10 %
cheaper, for +52 to +72 % of the race pass. The driver-side numbers of the variant's cold runs
(driver CPU 5.5 against 7.3 s on Pulse) were taken at load 26 to 52 and are not quoted.

**The two owed frame-cost checks** (both clean):

- **The shared waveform samples in the mixer** (`Sound { samples: Arc<Vec<i16>> }`, the Ninth
  round's memo): a throwaway example mixing 32 looping, pitch-shifted voices over 512-frame
  buffers, 20,200 buffers, `taskset` on one core, five interleaved runs of three builds of
  `mixer.rs` (`Vec<i16>` before the memo, `Arc<[i16]>` at its first commit, `Arc<Vec<i16>>` today).
  User instructions **64.40 G (`Vec`), 64.41 G (`Arc<[i16]>`), 64.07 G (`Arc<Vec>`, -0.5 %)**,
  spread 0.003 G, identical output checksums. The second indirection is a dependent load, a latency an
  instruction count does not see, so the quiet run (load 5.6 to 7.8, `perf stat -e cycles:u`, one pinned
  core): **ns per 512-frame buffer 192.1 [188.4..206.3] (`Vec`), 191.2 [183.1..192.3] (`Arc<[i16]>`),
  191.1 [182.2..193.9] (`Arc<Vec>`); cycles per 20,000 buffers 14.20 G, 14.18 G, 14.08 G.** No cost beyond the
  run-to-run spread, the shared build nominally the cheapest.
- **Menu frame times while the cross-race cache fills on leaving a race** (`Session::leave_race`):
  HD Fury, RACEBOX, one race, QUIT RACE from its pause menu, then 2.5 s on the main page, `--frame-log`
  with `OAG_PHASE_SPIKE_MS=0.001` (one `frame-spike` line, the frame thread's phases, per frame),
  five interleaved pairs at load 12 to 19, the fill on against off (`OAG_CENSUS_NOFILL`, a throwaway
  line in `race_cache::between_races`). The fill ran 509 to 680 ms (865 entries, 182 MB) and its
  window held 54 to 63 frames. Frame-thread CPU per frame over the window, pooled (296 frames each):
  fill on mean 2.37 ms, p50 0.08, p95 5.04, p99 76, max 91; fill off mean 2.12, p50 0.07, p95 4.08, p99 62, max 100.
  The two largest frames of each run (48 to 100 ms) are a page build that happens with the fill off too;
  per pair the fill-on mean is higher in two of five. No difference beyond the pair-to-pair spread.
  **Not measured: the Deck** (the fill is one more thread on four cores), and a drawn frame (a headless run
  has no present); both are the command above with `--frame-log` on the device.

**Ranked recommendation** (savings are of a cold first race's `race-build` on this desktop, from the
tables above; no Deck or phone number is measured):

1. **Create the pipelines on several threads** (done in the Fourteenth round: -69 to -70 % at six
   threads). The driver's compile is independent per pipeline
   (each call's wall time is 1.005 to 1.007 times its thread CPU time at load 6: RADV compiles on the
   calling thread, so the machine's other cores sit idle today; that says nothing about lock contention
   between two compiling threads), the 108 to 144 pipelines are known as the
   build asks for them, and 35 of them carry 70 % of the cost. Scheduling the measured per-pipeline CPU
   times on K workers in creation order (the rest of the stage, 13 %, kept serial; this is arithmetic on
   the layer's numbers, not a prototype): **K=2 -44 %, K=4 -65 %, K=7 -74 %** of Pulse's 6.17 s
   (to 3.5, 2.2, 1.6 s), -43, -64, -74 % of HD Anulpha's 8.9 s (5.1, 3.2, 2.3 s), -43, -64, -73 % of
   Vineta K's 9.9 s. Frame cost: none (the pipelines are the same ones). It helps the first launch on every
   platform, which nothing else here does. It needs the thread-local `pipeline_cache` scope
   (`race-load-transition.md`) to become one shared cache (two threads asking for one key must build it
   once), and more RAM at peak (71 KiB resident per pipeline is RADV's, the compiles' working memory is
   not measured). Assumes the driver scales across threads in one process, which the layer cannot show;
   measure with a prototype that creates the track drawable's 32 pipelines on K threads. The Deck has
   8 threads on 4 cores, so K=4 is the one to expect there, and the phone's three big cores fewer.
   Size M, confidence 60 that K=4 reaches -50 % or better. The Deck's ranked cuts below already list "start
   `race-build`'s circuit-independent stages while `race-load` runs" (craft, shields, weapons and post are
   2.2 s of Pulse's 6.2 s and 3.9 s of HD's 8.9 s, but their constants come from the team's hull
   models, so they follow Ship Select, not the circuit): the two combine.
2. **A persisted pipeline cache** (wgpu `PipelineCache`, the Third round's one `unsafe` exception): **0 on
   a desktop or Deck whose driver keeps its shader cache** (the warm-driver rows: -88 % of Pulse's
   race-build, -87 % of HD's, already free on the second launch), and it is empty on the first
   launch, which is the one this lane is about. It pays where the driver keeps nothing between runs:
   the S21's Mali (78 % driver, `Galaxy S21` above; whether Mali persists a blob is the open
   question there), and a cache the driver or the user wipes. A blob is rejected when the driver changes (its header
   carries the driver's pipeline cache UUID), so it is invalidated exactly when Mesa's cache is. Rank 2, for
   the phone only.
3. **Uniforms for the per-material constants: no.** -11 % (Pulse) to -20 % (HD) of the mesh pipelines at most
   (counterfactual above), -9.9 % of a cold Pulse launch and **+8.9 % of an HD one** for the one
   constant measured, and +46 to +72 % of the race pass's GPU time on every frame of every race. That
   is a trade ruled out (run time over load time), and the Deck figure that put the
   constants in says the same. Keep the constants.
4. **Drop the naga-side work** (the `wgpu-hal` stage cache, resolve-once, build-time SPIR-V of the Fifth
   and Sixth rounds): at most the 13 % of a cold race-build that is not the driver (and about the same
   share of a warm one it is already measured against). It does not touch the cold launch
   reported from play; its case is unchanged for a second race on a cold driver cache.

**Frame-thread work during the load** is nil: the first race frames create 0 or 1 pipelines
(0.1 ms) in a cold run. **A second race**: on the same circuit the 70 and 83 mesh pipelines are kept
(0 created; race 2's race-build 140 ms for Pulse and 424 ms for HD, with 38 and 48 pipelines of `oag-post`,
`oag-fx` and `oag-render` re-created each race at 2 ms of driver CPU, three runs, load 3 to 7); on
another circuit Pulse creates none (348 ms, load 8 to 28) and HD creates 44 and spends 4.6 s, 3.7 s of it the
driver (load 3 to 6). **Not done**: the Deck and the S21 (the maintainer's, and not needed here), a prototype
of threaded creation (the brief asked for an estimate), a Windows or NVIDIA run, and an HD circuit
other than the two named (the picker's `select` could not reach `06_Track` in release; `press left`
reaches `09_Track`).

**Reproducing.** `scripts/vk-census/README.md`; one cold run: `scripts/vk-census/run.sh <a scratch
directory of your own> <oag-game> <image> '<drive script of the Fourth round>'`, then
`scripts/vk-census/census.py steps <dir>/stderr` (the layer alone). With the patch applied
(`git apply scripts/vk-census/census-asks.patch`, `OAG_CENSUS=1`) `census.py asks` prints the constants
and the counterfactual. The GPU rows: a `--features perf-probe` build of main and of the variant,
`OAG_RENDER_GPU_BENCH=400 oag-game <image> --race --screenshot f.png --ticks 300 --size 1920x1080
--seed 7 --no-audio`, `bench race pass` on stdout. The scripts do not record the load average:
read `/proc/loadavg` beside each run.

### Fourteenth round (2026-12-03): a race scene's pipelines compile on worker threads

**Question** (the Thirteenth round's rank 1): does creating the race scene's pipelines on several
threads cut a cold first race's `race-build`, with the frame and the picture unchanged? **Result:
yes, by 69 % on Pulse PSP and 70 % on HD Anulpha on the workstation, and by 62 to 66 % with a warm
driver; the frame's instructions, the race pass's GPU time and the frame's pixels are the same. The
price is CPU and memory: the driver does 23 % more work when it compiles concurrently, and the
peak resident set during the build grows by 260 to 365 MB, given back once the race runs.**

**What changed.** Every mesh pipeline (`oag_mesh_render::mesh_render`, 63 of Pulse's 108 race-build pipelines and
most of HD's) is described by one `pipeline_cache::Request`; inside `race::Scene::new`'s
`BuildCacheScope` a cache miss is handed to a pool of worker threads (`pipeline_cache/compile.rs`) and
the build gets a `mesh_render::Pipeline` back at once, a handle that reads as the
`wgpu::RenderPipeline` and waits for its worker only if it is read before it is done. The scene build
goes on (decoding, uploads, the next drawable's requests) while the workers compile, and a new stage,
`scene: pipeline compiles`, waits for all of them before `Scene::new` returns, so no frame ever draws
with a pipeline still compiling. `Built` carries its group 0 and group 3 bind group layouts, which the
race drawables used to read off the pipeline (`get_bind_group_layout`) and which made the build
wait on its own pipelines (10 such reads per Pulse build before; 0 now, logged as
`race scene pipelines: N compiled on workers, M read before they were done`). The workers are half
the hardware threads the system reports, at most 6, none below 4 threads (6 here, 4 on a Deck or an
S21); `OAG_PIPELINE_WORKERS` sets the number, 0 builds inline. Outside that one scope (the viewer,
the menu previews' `KeptBuildCache`, the foliage worker, the `scene attachments` built after
`Scene::new`, every test) and on the web every pipeline is created inline as before
(`just check-web` checks the wasm32 build). wgpu holds no device-wide lock across
`vkCreateGraphicsPipelines` at this revision (read in `wgpu-core` and `wgpu-hal/src/vulkan`), and
its error scopes are per thread, so a validation error on a worker goes to the uncaptured-error
handler; no race-build code pushes a scope around a scene build.

**Method.** Release builds (`debug = line-tables-only`) of main `d124e8168` and of the branch, the
Thirteenth round's `--drive` route and layer (`scripts/vk-census/run.sh`, a fresh
`MESA_SHADER_CACHE_DIR` per cold run), base and branch interleaved, three runs each, load 8.1 to
10.1, a lead gate holding the lock throughout (the machine was never idle tonight). `census.py steps`
now prints the sum of every `scene` stage and the workers' pipelines as their own thread
(`pipeline-compil`).

**Cold, per step, ms** (median [min..max] of three; the branch's mesh compiles move into the new stage):

| Step (stage) | Pulse base | Pulse threaded | HD Anulpha base | HD Anulpha threaded |
| --- | ---: | ---: | ---: | ---: |
| targets and shadow maps | 4 [4..4] | 5 [4..5] | 78 [74..79] | 76 [72..80] |
| sky, track shine, caustics | 539 [538..539] | 26 [23..36] | 404 [402..412] | 126 [121..129] |
| track drawable | 2,469 [2,369..2,616] | 12 [12..15] | 3,866 [3,739..4,314] | 54 [54..57] |
| craft | 976 [974..1,018] | 5 [4..6] | 516 [472..550] | 18 [16..20] |
| collision, pads, gantry | 428 [426..456] | 8 [5..8] | 772 [638..799] | 28 [27..31] |
| shields, wrecks, plumes | 827 [754..861] | 15 [14..17] | 2,064 [2,061..2,124] | 12 [12..14] |
| weapon models | 283 [256..300] | 20 [18..21] | 1,799 [1,788..1,857] | 24 [24..28] |
| exhaust, sparks, beams, shadow, post | 54 [52..56] | 53 [52..62] | 69 [69..73] | 76 [70..88] |
| **pipeline compiles** (new) | - | **1,395 [1,383..1,672]** | - | **2,393 [2,303..2,603]** |
| scene attachments | 248 [239..258] | 279 [269..286] | 38 [38..48] | 36 [36..39] |
| **every scene stage** | **5,834 [5,645..6,070]** | **1,830 [1,790..2,112] (-69 %)** | **9,592 [9,488..10,065]** | **2,862 [2,756..3,053] (-70 %)** |
| whole 30-tick process, wall s | 8.11 to 8.51 | 4.15 to 4.84 | 13.00 to 13.54 | 6.24 to 6.55 |
| peak resident set, MB | 388 to 391 | 713 to 716 | 1,033 to 1,047 | 1,294 to 1,308 |

The same at load 22 to 58 (the first matrix, three pairs each, a lead gate running): Pulse 7.0 to 14.8 s
against 1.9 to 6.0 s, HD 9.3 to 19.1 s against 3.0 to 5.7 s. The estimate was -65 % at four threads and
-74 % at seven: six threads measure -69 to -70 %.

**Warm driver** (the cache directory filled by one run, then three interleaved runs, load 9 to 17):
Pulse 638 to 640 ms against 214 to 228 ms, HD 961 to 1,002 ms against 353 to 399 ms. Not slower: the naga
work of a warm build runs on the workers too. Peak resident set +20 MB (Pulse), +0 to 4 MB (HD).

**What the driver pays for concurrency.** Each call's wall time is still its thread CPU time (1.006
at six workers, 1.076 at two: no lock waits), but the CPU time per pipeline grows: 14.3 to 15.7 s of
driver CPU on the workers for HD's mesh pipelines against 8.4 to 8.9 s on one thread. User
instructions of the whole HD cold process (`perf stat -e instructions:u,cycles:u`, load 15 to 16):
base 77.19 and 77.20 G, one worker 77.33 G (the worker path adds nothing), six workers 95.19 and
95.26 G (**+23 %**), cycles 46.7 to 47.4 G against 70.8 to 77.7 G. So part is work the driver does
twice (most likely a shader stage two pipelines share, compiled by both before its in-memory cache
holds it; 131 pipelines are 91 SPIR-V modules) and part is lower instructions per cycle with six
compiles in flight. One cold HD run per worker count (load 9 to 15): 1 worker 8,768 ms, 2 7,169, 3
6,691, 4 3,911, 6 2,756 to 3,053 (above), 8 3,486 ms; peak resident set 1,039, 1,092, 1,145, 1,154,
1,294 to 1,308 and 1,449 MB, about 50 MB per worker (each compile's working memory, kept by the
allocator's per-thread arenas).

**Frame time and pictures.** The pipelines are the same objects: the 300-tick race frame
(`--race --screenshot --ticks 300 --seed 7 --size 1920x1080`) is **byte-identical** between base and
branch on Pulse PSP and HD Anulpha (`sha256` equal). A `--features perf-probe` build of each,
`OAG_RENDER_BENCH=300 OAG_RENDER_GPU_BENCH=300`, `taskset -c 4`, three interleaved pairs, load 22 to 28:
race pass GPU median Pulse 245.8 to 248.7 us against 246.9 to 247.5 us, HD 672.0 to 678.4 us against
670.6 to 676.1 us; `Scene::render` CPU median Pulse 198.7 to 267.0 us against 199.1 to 264.2 us, HD
186.9 to 211.5 us against 184.3 to 299.1 us (the CPU figure spreads 30 % run to run at that load; the
handle adds one pointer read per `set_pipeline`). The load-independent figure: user instructions per
recorded frame, `(I(OAG_RENDER_BENCH=2001) - I(OAG_RENDER_BENCH=1)) / 2000` under `perf stat -e
instructions:u`, two runs per cell, `OAG_PIPELINE_WORKERS=0` on the branch so its load does not vary:
**Pulse 5,939,281 and 5,940,795 against 5,941,412 and 5,938,139; HD 8,997,167 and 8,996,034 against
8,988,082 and 9,004,411**, the same within the run-to-run spread. Those are non-incremental builds of both
sides (`CARGO_INCREMENTAL=0`): two incremental release builds of the same commits gave +81 k (Pulse) and
+61 k (HD) instructions per frame, spread over symbols the change does not touch (the course's light
scale, the shadow conform, the collision tree), which is codegen placement and not this change; compare
frame instruction counts only between non-incremental builds.

**Memory through the race.** `VmRSS` and the count of `pipeline-compil` threads polled every 0.5 s
through a cold driven race (the census route's `--drive` script with `ticks 12000`, no layer), at
`OAG_PIPELINE_WORKERS=0, 2, 4, 6`, load 22 to 65. During the build the peak grows with the workers:
Pulse 384 (inline), 443, 634 and 700 MB; HD 1,031, 999, 1,137 and 1,269 MB. The workers have exited
at the join (no `pipeline-compil` thread in any race sample), and within a second of the race
starting every count is back at the same level: **Pulse 243 to 279 MB, HD 744 to 780 MB, inline or
threaded**. The extra is a load-time peak, freed once the race runs, not state the workers keep.
(A `--race --screenshot` run exits right after the build and samples only that peak: 337 against
671 MB on Pulse, 788 against 1,153 MB on HD; neither `MALLOC_ARENA_MAX=1` nor a periodic
`malloc_trim(0)` changes it.)

**The build after the workers.** `scene attachments`, built inline after `Scene::new`, takes 248 to 279 ms
on Pulse at load 8 to 10 (base, branch) and 407 to 471 ms (branch with no workers) against 821 to 824 ms
(branch with six) at load 50: something the compile burst leaves running (most likely the driver's
shader cache writes) slows the next inline compiles. Small against the saving; not read further.

**Leaving during a load.** A worker that finds the process exiting (`oag_thread::gpu_workers::stopping`)
fills its slot empty instead of compiling, so closing the game during a cold load does not wait out
the queue; a race left by its own load error (`stages::checkpoint`) still compiles what it had queued,
which the kept cross-race set then reuses.

**Tests.** `pipeline_cache::tests::pipelines_compiled_on_workers_are_the_ones_built_inline` (the same
pipeline set by key, every one created after the wait), `oag-mesh`'s
`threaded_pipelines::a_frame_drawn_with_pipelines_from_workers_is_the_inline_frame` (the same frame pixel
for pixel through `capture_pixels_from`; both turn red when `compile_on_workers` starts no worker) and
`pipeline_cache::compile::tests::a_request_made_owned_for_a_worker_keeps_every_field` (dropping the
constants on the worker's copy alone turns it red; the pixel test cannot see that on its quad), and
`pipeline_cache::tests::queued_compiles_are_skipped_once_the_process_is_exiting` (removing the exit
check turns it red).

**Not done: the Steam Deck is unmeasured.** The Deck (the maintainer's) and the S21 get 4 workers
(half their hardware threads; the default follows the hardware, not the platform). The S21 is measured
("The S21: pipeline workers at 0, 2 and 4, and a persisted pipeline cache" below): 4 beats 2 there. The
Deck's 4 cores are where the +23 % instructions and the build's peak memory (about 55 to 80 MB more per
worker on the desktop) would weigh most, so no figure here carries over to it. The pipelines `oag-post`, `oag-fx` and `oag-render` create (38 on Pulse, 48 on HD, 1 to 2 %
of a cold build's driver time) and the `scene attachments` built after `Scene::new` (18 on Pulse,
0.25 s) stay inline. The duplicate stage compiles are inferred from the instruction count, not read
in the driver.

**Reproducing.** `scripts/vk-census/run.sh <dir> <oag-game> <image> '<the Thirteenth round's drive
script>'` with `OAG_PIPELINE_WORKERS=0` for the inline path, `census.py steps <dir>/stderr`; the debug
line `race scene pipelines:` in the same stderr gives the worker count and the early reads.

### On a Steam Deck and a Galaxy S21 (2026-12-02)

**Question.** Does this drive's load work (the Seventh to Eleventh rounds) make the player's
race load faster on the two slow devices, per title, and what is the slowest stage left on each?
Measured as `--measure-race-load` and the `--drive` menu route's `race load: confirm to first race
frame` line, plus the `load_trace` table (`Reading a load from the log`).

**Result.** On the Deck every title is faster after the drive's work at all three resolutions: HD Fury
-27 to -30 %, Omega -18 to -25 %, Pulse PSP -6 to -8 %, Pure -7.5 to -9 %, 2048 -6 to -9 %, Pulse PS2
-1 to -4 % (its 1.1 s `livery and grid` and 1.5 s `race-build` are what the drive did not touch). On
the S21 Pulse PSP is -23 %, Pure -32 %, Pulse PS2 -19 %, HD Fury -17 %, and **2048 is unchanged
(16.40 s before, 16.20 s after, medians of 11 and 9 launches)**. The slowest remaining stage is **`livery
and grid` on the Deck's Pulse launches (0.5 to 1.1 s, `own_shield`'s hull shells on one thread)
and Omega's `race-load` path**, and **the Mali driver's shader compiler on the S21 (78 % of
`race-build`, which is 83 to 97 % of the load by title)**. Ranked cuts at the end of the section.

**The two builds.** Both are the dist profile (`just appimage-portable` for the Deck, so the
same build the earlier Deck table used; `OAG_APK_DEV_CLI=1 OAG_APK_PROFILEABLE=1 scripts/build-apk.sh
--arm64-only` for the S21), made in one worktree, never a second one:

- **after** is main at `b07b77f1c`.
- **before** is `6edcab6ff` (the commit before the drive) **plus two measuring-only changes,
  cherry-picked**: the `load_trace` branch (`0ed48548f`..`8d9aa9de7`, +0.05 % instructions, nothing
  else, `Reading a load from the log`) so the before side prints a stage table at all, and
  `4008bc12d` (the drive's `wait N` step and the confirm line, whose parent code it does not
  touch). Built as branch `device-load-base` (`23b6d5ab3`). `--measure-race-load` itself exists on
  both sides.

**Which race.** The profile's own selection, the same on both sides in every cell (the `racing on` log line): Pulse PSP and PS2 `16_Track`, Pure `01_Vineta_K`, HD Fury `talons_junction`, 2048 Altima, Omega Tech De Ra; a single race with the solo grid. (The earlier HD tables on this page raced Vineta K, so an HD figure here is not comparable with them.)

**Steam Deck method.** LCD Deck, Zen 2, 8 threads, 14.8 GiB, SteamOS in Game Mode (Steam's
client left running, AC, `powersave` governor, EPP `balance_performance`, `perf_event_paranoid`
2), load average 0.5 to 1.2. A private `XDG_*` tree holds a copy of the maintainer's `settings.toml`
(read, never modified) with `vsync = "off"`, `frame_limit = "unlimited"` and `pause_on_focus_loss =
false`, and symlinks to the Deck's images, DLC, mods and the extracted 2048 and Omega packages, so
**the settings are a player's, not defaults**: per-title render profiles (Pulse PSP FSR at 75 %,
shadows mapped, weather enhanced), `own_shield = true` (below). `--no-audio`, the extracted
AppImage run directly, `ENABLE_GAMESCOPE_WSI=0`. The three resolutions are `gamescope --backend
headless -W W -H H -w W -h H` (1280x800, 1920x1080, 3840x2160, on the Deck's real GPU: RADV
VANGOGH); a fourth check runs natively on Game Mode's `DISPLAY=:1`. Per cell: one warm-up launch of
each binary, then three launches per side interleaved base, after, base, after, each
`--measure-race-load 2` (run 1 is a fresh process; run 2 is the second race in the same process).
Median of three; min to max in brackets.

**Result, Steam Deck, warm shader cache, confirm to first race frame, run 1, ms.**

| Title | 1280x800 before | after | | 1920x1080 | | 3840x2160 | |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Pulse PSP `16_Track` | 3,481 (3,440-3,505) | **3,189** (3,166-3,358) | -8.4 % | 3,525 / 3,307 | -6.2 % | 3,833 / 3,568 | -6.9 % |
| Pulse PS2 | 3,956 (3,947-4,013) | **3,905** (3,837-3,909) | -1.3 % | 4,079 / 3,978 | -2.5 % | 4,335 / 4,178 | -3.6 % |
| Pure | 3,096 (3,079-3,128) | **2,865** (2,846-2,964) | -7.5 % | 3,238 / 2,986 | -7.8 % | 3,444 / 3,142 | -8.7 % |
| HD Fury Talon's Junction | 4,894 (4,875-4,926) | **3,450** (3,450-3,496) | -29.5 % | 4,951 / 3,600 | -27.3 % | 5,379 / 3,910 | -27.3 % |
| 2048 | 3,394 (3,363-3,408) | **3,176** (3,138-3,178) | -6.4 % | 3,491 / 3,228 | -7.5 % | 3,794 / 3,490 | -8.0 % |
| Omega Tech De Ra | 9,304 (9,192-9,490) | **7,592** (6,860-7,653) | -18.4 % | 8,773 / 6,862 | -21.8 % | 8,749 / 7,062 | -19.3 % |

Run 2 (the second race of the process) moves the same way (PSP -8.3 %, PS2 -4.0 %, Pure -6.7 %, HD
-29.9 %, 2048 -8.5 %, Omega -25.2 % at 1280x800). Natively on Game Mode's `:1` (borderless; the
log's window line says 1920x1080): Pulse PSP 3,867 to 3,600 ms (-6.9 %), HD 5,408 to 3,937 ms
(-27.2 %), three runs each. **No title is slower, at any of the three resolutions.**

Against the desktop (the Seventh round's table, HD Vineta K 2,428 to 1,832 ms and Pulse PSP 790 to 753 ms;
Tenth round: Pulse PSP -13 % after a 2 s dwell), the Deck's gains are of the same order on HD (-29 %)
and smaller on Pulse PSP (-8 %): the Deck's Pulse launch is not the desktop's disc-bound one (below).
The resolution adds 0.04 to 0.15 s at 1080p and 0.3 to 0.5 s at 4K to the Pulse, Pure, PS2, 2048
and HD launches, the same on both sides; Omega's 1280x800 row sits 0.5 s above its larger sizes on
both sides (the matrix ran 1280x800 first; the cause is not established).

**The `--drive` menu route, with the read-ahead (Tenth round), 1280x800, three runs each.** The
route walks Racebox, the picker and Ship Select, so `race-prefetch` runs; Pure and 2048 are not
in the table: their runs printed no confirm line (their first screens differ from the recipe, not
investigated, so a route per title is the command to write):

| Title, dwell on Ship Select | Before | After | |
| --- | ---: | ---: | ---: |
| Pulse PSP, 1 ms | 2,557 (2,551-2,610) | **2,303** (2,274-2,304) | -9.9 % |
| Pulse PSP, 2,000 ms | 2,611 (2,590-2,641) | **2,254** (2,250-2,259) | -13.7 % |
| HD Fury, 1 ms | 4,438 (4,433-4,479) | **2,956** (2,939-3,018) | -33.4 % |
| HD Fury, 2,000 ms | 5,466 (5,454-5,530) | **3,906** (3,904-3,920) | -28.5 % |
| Omega, 2,000 ms | 8,387 (8,326-8,427) | **6,279** (6,016-6,571) | -25.1 % |

Pulse PSP's 2 s dwell takes the same -13 % the desktop saw (2,611 to 2,254 ms against 917 to 808
ms), so the one extra thread of `race-prefetch` costs the Deck nothing. **HD is 1.0 s slower after
a 2 s dwell on both binaries** (4,438 and 5,466 before, 2,956 and 3,906 after, three runs each):
a clock sample (0.2 s, one run each) shows the Deck's CPU at **2.4 GHz throughout the dwell-2000
run and at 3.5 GHz for most of the dwell-1 run**. That the clock is the cause is a reading of two
runs, not a proof; it is a property of the Deck's governor, not of this build, and the same on
both sides. The `--measure-race-load` route sits mostly at 2.4 GHz with a few boosts (histogram
of one run each side: 2.0 to 2.5 GHz 71 and 47 samples of 96 and 88, 3.5 GHz 4 and 6), so its
figures above are base-clock figures.

**The loading screen does not stutter more.** `--measure-race-load` prints every main-thread frame
of the transition. Frames of the loading screen over 16.7 ms of work, run 2 (frame 0, the one that
builds the loading screen, excluded in the "worst" column), median of three launches, before /
after, at 1280x800 (1080p and 4K match):

| Title | Loading frames | Over 16.7 ms | Worst main-thread work after frame 0 |
| --- | ---: | ---: | ---: |
| Pulse PSP, PS2, Pure | 336-458 / 336-442 | 0 / 0 | 10-13 ms / 10-13 ms |
| HD Fury | 574 / 402 | 2 / 1 | 52 / 33 ms |
| 2048 | 392 / 364 | 1 / 1 | frame 0 only, 77 ms |
| Omega | 978 / 718 | 16 / 17 | 133 / 120 ms |

The threads the load itself starts (`race-banks`, `race-pads`, the CHD split) add no frame over
budget on any title on 8 threads, and the loading screen draws at 400 to 700 frames. **`race-prefetch`
is not covered by this table**: `--measure-race-load` presses LAUNCH on the first menu frame, so
the prefetch never runs in it, and it is told to stop when the load starts anyway; its own window
(Ship Select) was not frame-timed on the Deck, only the `--drive` route's confirm time above. A
windowed timed-tap walk with `--frame-log` and `OAG_PHASE_SPIKE_MS=0` dwelling on Ship Select
(`frame-thread-cpu.md`'s method) would settle it. What
stutters is already there: **Omega's loading screen has 16 to 17 main-thread frames of 20 to 60 ms
of work** (run 1: 39 frames) over its seven seconds, and **frame 0 costs 27 to 116 ms** (`span
launch_race (loading screen built)`: Pulse PSP 9 ms, HD 27 to 54 ms, 2048 75 ms, Omega 74 to 116
ms).

**Peak memory** (`VmHWM` read at 4 Hz, 1280x800, MiB, before / after): Pulse PSP 257 / 274, PS2
387 / 384, Pure 251 / 254, **HD 1,145 / 922 (-19 %)**, 2048 704 / 704, **Omega 1,655 / 1,778
(+7 %)**. The Omega rise is the second archive handle and the banks thread (Seventh round, "Omega
peak RSS +116 MiB open"), larger here than on the desktop.

**First launch, empty shader cache** (`XDG_CACHE_HOME` fresh, so Mesa's cache is empty, run 1
only): Pulse PSP 29,767 ms (29,717-29,993) to **27,335 ms** (27,294-27,488), -8.2 %, three each; HD
26,593 to 25,066 ms (-5.7 %), two each. **A player's first race on a Deck takes 27 s**, of which
`race-build` is 25 s (`scene: track drawable` 11.7 s, `shields, wrecks, plumes` 5.9 s, `craft`
3.0 s, `sky, track shine, caustics` 2.9 s in the base run) and every race after the first in the
Mesa cache's life takes 3 s. `Third round` measured this as the driver's compile that Mesa's own
cache already skips on a second launch; this is that cost in seconds on the Deck.

#### Where a warm Deck launch goes (after, 1280x800, run 2)

Stage times in ms, median of three, before / after. The before side has no `race-banks`, `race-pads`
or `race-prefetch` rows (the threads are new): its `sound banks` row on `race-load` is the after
side's `sound banks: read` on its own thread.

| Title | Load wall, run 2, before / after | The largest stages, after (ms) |
| --- | ---: | --- |
| Pulse PSP | 2,960 / 2,685 | `race-load` 1,039 (`livery and grid` 578, `track inputs` 151), `race-build` 1,638 (`scene: track drawable` 488, `targets and shadow maps` 485, `shields, wrecks, plumes` 210) |
| Pulse PS2 | 3,451 / 3,301 | `livery and grid` 1,098, `scene: track drawable` 435, `targets and shadow maps` 397, `track model` 270 |
| Pure | 2,712 / 2,512 | `race-load` 998 (`livery and grid` 517), `race-build` 1,500 (`targets and shadow maps` 496, `track drawable` 325, `shields, wrecks, plumes` 224) |
| HD Fury | 4,540 / 3,102 | `track model` 1,605 to **792** (of which `track model build` 677), `pad models: read` 660 on `race-pads`, `sound banks: read` 401 on `race-banks`, `effects library` 371 to 259, `scene: track drawable` 498 |
| 2048 | 3,093 / 2,808 | `track model` 1,332 to 1,366 (`track model build` 1,302 of it), `livery and grid` 375, `sound banks: read` 373 on `race-banks`, `scene: track drawable` 323 |
| Omega | 8,257 / 6,094 | `track model` 3,003 to 2,656 (`track model build` 2,611), `sound banks: read` 2,437 on `race-banks`, `livery and grid` 1,748, `scene: track drawable` 497 |

Omega's path is the `race-load` thread: `livery and grid` 1.8 s, then `track model` 2.7 s, then 0.55
s, and `race-build` starts at 5.1 s of 6.1 s. The wall is shorter than the sum of the rows because
the banks and pads read beside it.

**`livery and grid` is the Deck's slowest Pulse stage, and it is a setting.** 580 ms on Pulse PSP
against 11 to 28 ms on the desktop's fresh profile. `perf record -e cpu-clock:u -F 999 -p <pid>`
(user mode, the unstripped dist binary; `perf_event_paranoid` 2 allows nothing wider) puts
`oag_livery::one` at 12.0 % of all samples and `perf report --sort srcline` puts them in
`crates/livery/src/own_shield/offset_surface.rs` (the surface-nets distance field of the
`own_shield` shell, built for each of the eight teams' hulls on the one `race-load` thread). The
maintainer's profile has `own_shield = true` (default `false`; the rule is on for Pulse and Pure).
Switching it off in a copy of the profile, three launches of the after binary, Pulse PSP:
`livery and grid` **578 to 28 ms**, confirm to first frame **3,189 to 2,740 ms (-14 %)**
(2,857, 2,740, 2,724). Pulse PS2's `livery and grid` is 1.1 s and Pure's 0.5 s, the same stage under the same
setting (not profiled on those two); Omega's 1.8 s is another cost (883 MiB of hull textures read, 741 ms of it in the disc
source).

`race-build` is 44 % of a Pulse PSP launch's user samples, and inside it naga's validation and
SPIR-V write dominate (`Scene::new` 12.9 % self with its inlined callees, `naga::valid` 3.5 %,
`naga::back::spv` 1.5 %): the driver is 0.8 % of the thread's samples (`libvulkan_radeon.so`), as
`Third round` found on the desktop. `menu-source` takes 8 to 10 % of HD's and Omega's samples
beside the load, and Omega's `race-banks` thread spends 19 % of all samples in
`atrac9dec::Atrac9Decoder::decode`.

#### On the Galaxy S21

**Method.** SM-G991B (Exynos 2100, Mali-G78 MP14 driver r38p0, 7 GiB, Android 14, 2320x1080
at 120 Hz), on USB at 100 % battery, `--no-audio --no-intro --measure-race-load 2` from the launch
file, a profile that has run before (default settings: `own_shield` off, vsync off, frame limit 240).
Each launch waits for the AP sensor to read 33.0 degrees C or less (`dumpsys thermalservice`;
waits of 0 to 270 s), then the app is force-stopped, a fresh `oag-game.log` is started and the
run's `logcat` and log are kept. **Installs interleave**: install the before APK, one launch per
title, install the after APK, one launch per title, three rounds (Pulse PS2 needed rounds 2 to 5:
the first launch after an install sometimes took the app over 2.5 s to appear, and the script
gave up on it, which lost three PS2 launches; the wait is 30 s now). Peak memory is `VmHWM` of `/proc/<pid>/status` at 1 Hz, which includes the GPU's
mappings (Perfetto's PSS read 309 MB for Pulse on `4fb044e`; this is not that figure). The
AP sensor ends every launch at 47 to 54 degrees C, so run 2 and later launches have a hot
phone: **run 1 is the figure**, run 2 is quoted only where the two agree. Medians of three
launches (ps2: four before, three after).

| Title | Before, run 1 | After, run 1 | | Run 2, before / after | `VmHWM` MiB, before / after | Distinct pipelines built, before / after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pulse PSP | 17.8 s (17.6-18.7) | **13.7 s** (13.7-13.9) | -22.9 % | 19.0 / 13.7 s | 851 / 850 | 85 / 62 |
| Pure | 17.9 s (17.8-18.2) | **12.2 s** (12.0-12.5) | -31.9 % | 20.2 / 13.3 s | 850 / 830 | 92 / 63 |
| Pulse PS2 | 17.2 s (16.9-17.6) | **13.9 s** (13.9-14.2) | -18.9 % | 16.9 / 13.7 s | 949 / 940 | 79 / 60 |
| HD Fury Talon's Junction | 39.0 s (38.5-42.9) | **32.3 s** (31.6-32.6) | -17.2 % | throttled (see below) | 3,391 / **2,944** (-13 %) | 85 / 81 |
| 2048 | 16.3 s (16.3-16.5) | 16.4 s (16.2-16.9) | **+0.7 %** | 20.1 / 18.2 s | 2,274 / 2,349 | 47 / 47 |
| Omega | not measured: its 46 GB of packages do not fit the 13 GB the phone has free | | | | | |

**The gain follows the pipelines, and 2048 gains nothing.** A pipeline costs the S21 0.2 s (Pulse
PSP: 13.7 s over 62 built) to 0.35 s (HD Fury: 32 s over 81), and the Eighth round's cut (85 to 62
distinct pipelines on Pulse PSP, 92 to 63 on Pure, 79 to 60 on PS2) is the whole gain on those
three: -23 %, -32 %, -19 % of the wall clock, against -13 %, -15 % and -4 % instructions on the
desktop. HD's pipelines went 85 to 81, and its gain is the Seventh and Ninth rounds' reads (the
`track model` stage 4.5 to 1.9 s). 2048's 47 did not move, so it stays at 16 s. **HD's run 2
cannot be read**: the phone throttles inside the load (AP 50 degrees C at the end, 39.0 / 52.2 s
before / after, 33.7 to 53.9 s inside the after launches).

**Top stages per title, S21, run 1, seconds, median of three launches (PS2 four before), before / after:**

| Title | Load wall | `race-load` lands at | `scene: track drawable` | `shields, wrecks, plumes` | `sky, track shine, caustics` | `track model` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pulse PSP | 17.6 / 13.5 | 0.5 / 0.5 | 6.7 / 5.6 | 2.7 / 1.5 | 2.2 / 1.1 | 0.0 / 0.0 |
| Pure | 17.6 / 11.9 | 0.5 / 0.4 | 6.6 / 5.7 | 3.4 / 1.4 | 2.4 / 0.9 | 0.0 / 0.0 |
| Pulse PS2 | 16.9 / 13.7 | 1.6 / 1.5 | 6.6 / 5.3 | 2.3 / 1.6 | 0.6 / 0.7 | 0.3 / 0.2 |
| HD Fury | 38.6 / 32.0 | 7.3 / 3.5 | 14.6 / 13.8 | 5.6 / 5.4 | 0.7 / 0.7 | 4.5 / 1.9 |
| 2048 | 16.1 / 16.2 | 2.9 / 2.7 | 7.8 / 8.1 | 2.2 / 2.3 | 0.6 / 0.6 | 1.5 / 1.6 |

(Wall here is the stage table's, 0.1 s under the confirm time above.)

**What the S21 spends a load on.** `race-load` lands at 0.45 s on Pulse PSP and Pure and, on HD, at 7.3 s before and 3.6 s after;
`race-build` is 13.0 s of Pulse PSP's 13.5 s (96 %), 11.6 s of Pure's 11.9 s (97 %), 12.2 s of PS2's
13.7 s (89 %), 28.6 s of HD's 32.0 s (89 %), 13.5 s of 2048's 16.2 s (83 %): `scene: track drawable` alone is 5.6 s on Pulse PSP, 5.7 s on Pure, 13.8 s on HD. `simpleperf record
--app org.openantigrav.game -e cpu-clock -f 1000 -g --duration 20` on a Pulse PSP launch of the
after APK (`OAG_APK_PROFILEABLE=1`, 23,255 samples, the unstripped `liboag_android.so` as
`--symfs`): by thread `race-build` 49.5 %, `android_main` 15.9 %, **`mali-compiler` 15.2 %**,
`menu-source` 8.9 %, `mali-cmar-backe` 7.5 %; by library, inside `race-build`, **`libGLES_mali.so`
78.3 %** (`cmpbep_node_iter_init`, `mem2reg`, `cmpbep_do_inline_functions`,
`_essl_graph_get_in_post_order`: the driver's shader compiler), `libc` 13.3 %, our code 6.0 %.
**The Mali driver compiles every pipeline on every launch**: the launches of rounds 1 to 5 agree
within a second, and run 2 of a process takes as long as run 1 (Pulse PSP 17.8 and 19.0 s before, 13.7
and 13.7 s after; the hot phone adds the difference), so the driver keeps nothing across launches
that this app can use. Unlike RADV (`Third round`: the driver is under 1 % of `race-build`), the
driver is the load.

#### What a Pulse launch costs on each device, side by side (after, warm)

| | Steam Deck, 1280x800 | Galaxy S21 | Desktop (Eleventh round's machine) |
| --- | ---: | ---: | ---: |
| Pulse PSP, confirm to first race frame | 3.2 s | 13.7 s | 0.8 s (Tenth round, `--drive`) |
| `race-load` / `race-build` | 1.0 / 1.6 s | 0.45 / 13.0 s | 0.23 / 0.56 s (before the Eighth round) |
| Driver share of `race-build` | 0.8 % | 78 % | under 1 % |

#### 2048's press-to-loading-screen stage on the S21

The first set of launches read 215 ms (`launch: loading screen, worker spawn`, the main thread's
body of `Session::start_race_loading`) before and 410 ms after. Repeated, with `OAG_APK_VERSION_CODE`
set equal so one APK installs over the other, Play Protect's dialog dismissed, the AP gate kept
and the order of the pair reversed in the second set:

| Set | Before, run 1 (3 launches) | After, run 1 (3 launches) |
| --- | ---: | ---: |
| Before first (rounds 21-23) | 155 ms (152-181) | 253 ms (193-296) |
| After first (rounds 31-33) | 176 ms (172-177) | 192 ms (178-214) |
| All valid launches | 174 ms (n=12) | 214 ms (n=9, range 178-416) |

`simpleperf record -e cpu-clock -f 4000 -g --duration 9` of one launch of each APK (153 ms against
226 ms of stage): the main thread is on-CPU for the whole stage in both, and the two profiles
match function for function. `Shell::clone` takes 224 and 234 samples (about 57 ms), then
`Stage::race_loading` calls `Renderer::new`, whose `write_texture` allocates a staging buffer
(`vkAllocateMemory`, in the Mali driver's `cmem_heap_alloc`): 139 samples before, 196 after, the
only rows that grew, and `mali-mem-purge` runs in both. The code on that path is unchanged
between the two builds (`git diff` of `crates/game/src/render`, `loading` and `present` is empty
apart from the dev overlay; `start_race_loading` gains `live::set` and `read_ahead.take()`, which
have no samples). The order effect (155 against 253 ms with the before APK first, 176 against 192
with the after APK first), the unchanged confirm time and the driver's own allocation make it
device state (GPU memory churn between launches), not this drive's code; ten to fifty
milliseconds of a 16 s load either way. The Deck's stage is 75 and 78 ms.

### The S21: pipeline workers at 0, 2 and 4, and a persisted pipeline cache (2026-12-03)

**Question.** Which pipeline-worker count should a phone use (the hardware rule gives the S21 4), what
does it cost in memory and frame time, and would a persisted `wgpu::PipelineCache` cut the second
launch's cold build? **Result: keep 4** (Pulse PSP confirm-to-first-race-frame 14.4 s inline, 10.2 s at
2, **9.1 s at 4**; HD Fury 33.1, 22.6, **18.6 s**), at +119 MiB peak resident memory on Pulse and no
change in the race. **A persisted cache cuts the second launch to 1.8 s (Pulse) and 5.0 s (HD)**,
-81 % and -73 % on top of the 4 workers; measured here with a throwaway prototype, wired in "The
persisted pipeline cache" below.

**Method.** SM-G991B (Mali-G78 r38p0), `OAG_APK_DEV_CLI=1 OAG_APK_PROFILEABLE=1 scripts/build-apk.sh
--arm64-only` of main `8dd552164`, USB, `--no-audio --no-intro --measure-race-load 2` from the launch
file with `OAG_PIPELINE_WORKERS=N` as its own line and `OAG_LOG_FILE_FILTER=warn,oag=debug` for the
stage table. Each launch waits for the AP sensor to read 33.0 degrees C or less, so the loads all start
at AP 32 to 33 and skin 29 to 32 and end at AP 41 to 57. Three launches per count and title, the order
rotated by round (0 2 4, then 2 4 0, then 4 0 2) so thermal drift falls on every count alike. Memory is
`VmHWM` of `/proc/<pid>/status` polled every 0.2 s (it includes the GPU's mappings), with the count of
`pipeline-compil` threads beside it, which read 0, 2 and 4 as asked. The unset default read 4 threads on
this phone, so `available_parallelism` is the 8 the rule expects. **Run 1 is a cold launch** (the driver
keeps nothing across launches, "On the Galaxy S21" above); **run 2 is the second race of the process**,
which reuses the first's pipelines (the Twelfth round) and builds none. A build with "The persisted pipeline cache" below
keeps one in a windowed run, so a cold launch there also needs the cache directory
(`<cache dir>/oag/pipelines`) deleted first, or `OAG_PIPELINE_CACHE=0`.

| Median [min..max] of three | 0 (inline) | 2 | 4 (default) |
| --- | ---: | ---: | ---: |
| Pulse PSP, run 1, confirm to first race frame, s | 14.42 [14.15..14.55] | 10.15 [10.04..10.51] | **9.12** [9.01..9.15] |
| Pulse PSP, run 1, `race-build`, s | 13.60 [13.45..13.84] | 9.52 [9.33..9.62] | **8.42** [8.20..8.43] |
| Pulse PSP, run 2, s | 1.55 [1.35..1.69] | 1.38 [1.33..1.38] | 1.36 [1.34..1.39] |
| Pulse PSP, `VmHWM`, MiB | 852 [847..857] | 895 [886..896] | 971 [970..976] |
| HD Fury, run 1, confirm to first race frame, s | 33.05 [32.08..36.17] | 22.61 [21.44..22.66] | **18.62** [17.25..21.10] |
| HD Fury, run 1, `race-build`, s | 29.43 [28.58..31.06] | 18.49 [18.02..18.82] | **14.54** [13.90..17.04] |
| HD Fury, run 2, s | 5.06 [4.73..5.99] | 6.32 [5.00..6.87] | 5.82 [5.63..6.26] |
| HD Fury, `VmHWM`, MiB | 2,921 [2,869..2,931] | 2,881 [2,854..2,986] | 2,851 [2,734..2,950] |

**Reading it.** 4 beats 2 by 1.0 s on Pulse and by 4.0 s on HD, with no overlap between the two
counts' ranges on either. The memory price is Pulse only: +43 MiB at 2 workers, +119 MiB at 4; HD's
peak is set elsewhere (probably its textures) and does not move with the count. None of our launches
was killed: `lmkd` logged kills of other processes during HD loads at every count, and `MemAvailable`
was 3.0 to 3.7 GB at launch. HD's run 2 builds no pipeline and its spread (4.7 to 6.9 s) is not ordered by the
count; it is read as the phone's heat, which this does not prove. The default therefore stays: half the
hardware threads, at most 6, none below 4.

**Frame time in the race is unchanged.** `--race --autopilot --seed 1 --frame-log --script 110:quit`
(Pulse PSP, 85 racing seconds from the 21st line, each run from AP 33.0), median frame time: **inline
11.57 and 11.68 ms, 4 workers 11.48 and 11.74 ms** (p99 14.5 to 14.7 ms, GPU 5.5 to 6.0 ms, all four).
In the load-timing runs above the `pipeline-compil` count is above 0 only during run 1's build and reads
0 from there to the end of the process (both races and run 2's load).

**One baseline moved, open.** 0 workers read 14.4 s on Pulse against the 13.7 s of the same phone on
`b07b77f1c` above (HD 33.1 against 32.3). Both builds compile inline, so the difference is not the
workers; nothing here separates the commits between them. Settle it by interleaving an APK of each at
`OAG_PIPELINE_WORKERS=0` with the AP gate.

**The persisted cache (prototype, not wired).** A `wgpu::PipelineCache` created from
`$XDG_CACHE_HOME/oag/vk-pipeline-cache.bin`, passed to the mesh pipelines' `Request::create`
(`pipeline_cache/compile.rs`), its `get_data` written after the race build's warm-up, with
`Features::PIPELINE_CACHE` requested. One launch per cell except two warm launches per row, all with the
AP gate; the control is the prototype APK with the cache off, which reads like the base build.

| Confirm to first race frame, run 1, s | no cache | cache object, no blob | blob from the last launch (two runs) |
| --- | ---: | ---: | ---: |
| Pulse PSP, 4 workers | 9.05, 8.81 (control); 9.12 base | 5.96 (and 5.48 in a later seeding run) | **1.79, 1.72** |
| Pulse PSP, inline | 14.42 base | 6.92 | **2.44, 2.35** |
| HD Fury, 4 workers | 17.68 (control); 18.62 base | 13.51 | **5.09, 4.93** |
| HD Fury, inline | 33.05 base | 15.86 | **6.59, 5.88** |

- With the blob, `scene: pipeline compiles` falls from about 5 s to 4 to 9 ms and `scene attachments`
  from 1.7 to 0.3 s (Pulse). A Mali driver does keep its compiled shaders in the blob.
- **A cache object with no blob already cuts a first launch** (Pulse 9.1 to 5.5 to 6.0 s at 4 workers,
  14.4 to 6.9 s inline). The likely reason, not read in the driver, is that Mali shares a compiled stage
  between pipelines only through a cache object. This half needs no file and no stale-blob story.
- The blob is 1.13 MB (Pulse) and 1.82 MB (HD), written in 2 to 10 ms. Peak memory on Pulse with a blob
  is 821 to 837 MiB, below the inline build's 852 and the 4-worker build's 971: the compile peak goes
  with the compiling. HD's does not move.
- **Same pixels and same frame time.** `--race --screenshot --seed 7 --ticks 300 --size 1920x1080` on
  the phone, cache off twice and cache on twice with a warm blob: one `sha256` for all four (the cached
  runs took 2.1 s against 6.3 s, so the blob was hit). Race frame time with the blob 11.55 and 11.54 ms
  against 12.03 and 11.57 ms without.

**What a real implementation still needs** (the prototype is none of these): the `unsafe`
`create_pipeline_cache` call under the allowance for a large benefit, with its
`// SAFETY:` line; the cache on every pipeline of a race, not the mesh ones alone; a file keyed per
adapter (`wgpu::util::pipeline_cache_key`; wgpu-core's header already rejects another device or driver
version, and the driver keys entries on the shader, so a changed shader misses); an atomic write off the
frame thread (`oag_io`); a clean no-op where the backend has no cache; and a re-check that the
`--presented` captures are byte-identical, because the prototype requested `Features::PIPELINE_CACHE`
through `mesh_render::device::optional_features`, which reaches every `request_device` in the workspace. The Deck and the desktop
are not measured with it (RADV keeps its own disk cache; "Third round" put a pipeline cache at 1 % over
it), and the S24's driver is not measured.

Safe for determinism: no code changed. The prototype is a measurement throwaway outside the simulation
crates.

**Reproducing.** (A later build keeps a pipeline cache: delete `<files>/cache/oag/pipelines` before each
launch, or add `OAG_PIPELINE_CACHE=0`.) The launch file (`docs/tools/android.md`), pushed to `files/oag-args.txt`, one argument
a line: the image path, `--no-audio`, `--no-intro`, `--measure-race-load`, `2`,
`OAG_LOG_FILE_FILTER=warn,oag=debug`, `OAG_PIPELINE_WORKERS=N` (leave the line out for the default; the
prototype's cache arm adds `OAG_PIPELINE_CACHE=1`). Before each `am start`: `am force-stop`, delete
`files/state/oag/logs/oag-game.log`, and wait until `dumpsys thermalservice` ("Current temperatures from
HAL") reads `mName=AP` at 33.0 or less. Memory and threads, on the device, started before the app:

```sh
p=; while [ -z "$p" ]; do p=$(pidof org.openantigrav.game); sleep 0.1; done
while [ -r /proc/$p/status ]; do
  grep -E '^Vm(HWM|RSS)' /proc/$p/status; cat /proc/$p/task/*/comm | grep -c pipeline-compil; sleep 0.2
done
```

The confirm lines are in `logcat` (`race load run N: confirm to first race frame`), the stage tables in
`oag-game.log`. Frame time: the image path, `--race --no-audio --no-intro --autopilot --seed 1
--frame-log --script 110:quit`, medians over the 21st to 105th `frame-log stage=race` lines. Pixels:
the image path, `--race --no-audio --no-intro --seed 7 --ticks 300 --size 1920x1080 --screenshot
<files dir>/shot.png`, then `adb pull` and `sha256sum`.

### The persisted pipeline cache (2026-12-03)

**What is wired.** `oag_gpu::driver_cache` gives a device a `wgpu::PipelineCache`
(`Features::PIPELINE_CACHE`, which only wgpu's Vulkan backend advertises: Linux, Windows and
Android; Metal, Dx12, GL and WebGPU have none and run as before). Every pipeline of `oag-mesh`,
`oag-post`, `oag-fx`, `oag-render`, `oag-present` and the game's UI passes it. A windowed game
installs it before the first pipeline and writes it after each race build, on the race-build
thread, and when the device is dropped. No file work is on the thread that draws: `install`
registers the device and returns, a thread of its own reads the file and makes the cache, which the
first pipeline waits for, and the drop hands the save to another. Both threads are registered in
`oag_thread::gpu_workers`, so the process waits for them (60 s at most) before it exits. On the
S21 the load had ended before the first pipeline asked in all ten launches that read one. The file is
`<cache dir>/oag/pipelines/wgpu_pipeline_cache_vulkan_<vendor>_<device>.bin` (`data/cache/pipelines`
in a checkout), written atomically (`oag_io::write_shared`). A headless capture has no cache unless
`OAG_PIPELINE_CACHE=1`; `OAG_PIPELINE_CACHE=0` turns it off everywhere.

**The `unsafe`.** `create_pipeline_cache` is the one `unsafe` wgpu call, allowed for
the size of the gain; no other hatch. wgpu's header names the adapter and the driver version but checks
no payload (its hash field is reserved), so ours wraps it: a key over vendor, device, adapter name,
driver, driver info and a digest of the build's `.wesl` and `.wgsl` sources and pinned wgpu and naga
(`crates/game/build.rs`), the length, and a hash of the payload. A file failing any of the three is
removed and an empty cache made. wgpu refusing the data (an adapter key in its own header that does not
match is an error even with `fallback: true`, and uncaught it is fatal) is caught by an error scope and
treated the same. The digest does not cover the screen-filter presets under `assets/`, a mod's
shaders or override constants: the driver keys each entry on the compiled shader and state, so a
changed one misses and is compiled. The tests are `crates/gpu/src/driver_cache/tests.rs`; dropping the payload check,
the key check, the error scope, the wait for the load, or either thread turns one of them red. It is no defence against someone who can write
the player's cache directory.

**The first launch is faster too**, without any file: the cache *object* alone. Interleaved, order
flipped each round, three launches per cell, the prototype APK of "The S21" above, each from AP 33.0
or less:

| Confirm to first race frame, run 1, median [min..max] | no cache object | empty cache object |
| --- | ---: | ---: |
| Pulse PSP, 4 workers, s | 8.80 [8.72..9.58] | **5.53** [5.47..5.59] |
| Pulse PSP, inline, s | 14.31 [14.13..14.35] | **7.12** [7.08..7.27] |
| HD Fury, 4 workers, s | 17.72 [16.82..18.71] | **12.79** [12.17..12.90] |
| Process CPU, Pulse 4 workers, s | 38.5 [38.3..39.6] | 24.7 [24.3..25.3] |
| Process CPU, Pulse inline, s | 29.4 [29.2..29.4] | 16.3 [16.3..16.6] |
| Process CPU, HD 4 workers, s | 83.9 [79.7..87.1] | 61.4 [58.2..61.7] |

The CPU time falls with the wall time, inline too, so the driver does less compile work; it is not a
threading or lock effect. The reading, not read in the driver: Mali reuses a compiled shader stage
between pipelines only through a cache object the application hands it, and a race's pipelines share
stages (Pulse's 108 pipelines are 73 SPIR-V modules, "Thirteenth round"). On the workstation's RADV,
which keeps its own, an empty object changes nothing (below).

**S21, the wired build.** One APK (`37e56daaf`), three launches per cell, interleaved, AP gate;
"off" is `OAG_PIPELINE_CACHE=0`, "first" has the file deleted, "second" reads what "first" left:

| Median [min..max] of three | off | first launch | second launch |
| --- | ---: | ---: | ---: |
| Pulse PSP, run 1, confirm to first race frame, ms | 8,878 [8,811..9,070] | **5,279** [5,181..5,289] (-41 %) | **1,430** [1,399..1,501] (-84 %) |
| HD Fury, run 1, ms | 17,118 [17,051..17,363] | **11,769** [11,596..12,264] (-31 %) | **4,447** [4,336..5,025] (-74 %) |
| Pulse PSP, run 2 (second race of the process), ms | 1,330 [1,323..1,459] | 1,020 [1,013..1,024] | 952 [930..967] |
| HD Fury, run 2, ms | 4,880 [4,775..6,275] | 4,756 [4,366..4,972] | 4,172 [4,074..4,176] |
| Pulse PSP, `scene: pipeline compiles`, ms | 5,134 | 2,955 | 12 [7..30] |
| HD Fury, `scene: pipeline compiles`, ms | 11,054 | 6,309 | 126 [6..490] |
| Pulse PSP, `scene attachments`, ms | 1,811 | 351 | 134 |
| Pulse PSP, `VmHWM`, MiB | 972 [967..976] | 966 [964..974] | 844 [840..849] |
| HD Fury, `VmHWM`, MiB | 2,946 [2,894..2,973] | 3,028 [3,000..3,104] | 2,941 [2,937..2,958] |

HD's first launch has a higher process peak here (the memory paragraph below). The
file is 1.25 MB (Pulse), 1.9 to 2.0 MB (HD), one per adapter, so it gathers every title and circuit
raced (2.8 MB after both; a file past 64 MiB is discarded); it is read in 0.1 to 10 ms and written in 7 to 48 ms on the race-build thread. Mali's data is not byte-stable, so a race build rewrites the
file even when nothing was compiled. One of the three HD second launches still compiled for 490 ms and
grew the file from 1.95 to 2.04 MB; which pipelines those were is not established.

**HD's first launch and memory.** The first race does not hold the table's +80 MiB. Split by race
in the same samples (medians of three, off / first / second): the first race's steady `VmRSS`
2,837 / 2,839 / 2,834 MiB and its load's peak 2,894 / 2,931 / 2,894; the second race of the process
steady 2,874 / 2,940 / 2,916, ranges overlapping. A driven race of its own (`--race --autopilot
--seed 1 --script 60:quit`, build `ffd061e`, three per arm, each from AP 33.0): `VmRSS` median of
the last 20 s 2,749 [2,722..2,814] off, 2,795 [2,599..2,858] first, 2,780 [2,693..2,783] second;
peak `VmHWM` 2,803 / 2,868 / 2,822; `dumpsys meminfo` native heap PSS 45 s in 668 [667..676] / 688
[660..706] / 651 [649..655] MiB. Every range of the first launch overlaps the "off" one, so these
runs resolve no held cost; a held 20 to 45 MiB is not excluded. The cause of the load peak is not
shown: the reading is the driver's own memory while it compiles into an empty cache.

**The threaded build** (`ffd061e`), one launch per cell: Pulse PSP 8,951 / 5,505 / 1,461 ms and HD
18,578 / 12,210 / 4,914 ms (off / first / second), inside the table's spread except HD "off" and
Pulse "first", which are 1.2 s and 0.2 s above it.

**Same pictures.** Phone, `--race --screenshot --seed 7 --ticks 300 --size 1920x1080`, off, first,
second, off, second: one `sha256` per title across all five (Pulse PSP and HD), the second launches
taking 2.2 against 6.6 s and 5.2 against 15 s. Workstation RADV, plain and `--presented`, Pulse PSP,
Pulse PS2 and HD: off, first and second are byte-identical files, and their decoded pixels equal the
build before this change (`identify -format '%#'`; the PNG's text names the commit, so those files
differ).

**Same frame time.** Phone, the autopilot race of "The S21" above, off and on twice each (order
mirrored), each from AP 33.0, median frame time: Pulse PSP off 11.71 and 11.90 ms, on 11.97 and
11.73 ms (GPU 6.2 to 6.3 ms in all four); HD Fury off 73.0 and 72.9 ms, on 70.7 and 71.5 ms (GPU 53
to 55 ms). Workstation, `bench-render.py run pulse hd`, three runs each, interleaved, load 9 to 60:
`gpu_us` p50 Pulse 186 and 186, HD 693 and 688; `frame_us` p50 ranges overlap (Pulse off 974 to
1,276, on 931 to 1,349; HD off 1,608 to 2,214, on 1,584 to 2,460); the final state hash is the same
in all twelve runs.

**Workstation (RADV, `--drive` menu route, load 12 to 49).** RADV's own disk cache already serves a
second launch: with it warm, no arm differs (Pulse 0.47 to 0.66 s, HD 1.4 to 2.4 s, medians of three,
inside the load's noise). With Mesa's cache deleted before each run, a second launch with our file
alone takes Pulse from 2.8 to 0.56 s and HD from 5.4 to 2.5 s (three runs each); that state needs
Mesa to have evicted or lost its cache while the driver stayed the same. First launch, Mesa cold,
five interleaved runs, `perf stat -e instructions:u` of the whole route, medians in G: before this
change 56.46 (Pulse) and 98.86 (HD), `OAG_PIPELINE_CACHE=0` 56.46 and 97.52, empty cache 57.03
(+1.0 %) and 97.53 (-1.3 %). The runs themselves step by about 1 % within one arm, so no first-launch
cost or gain beyond that. Wall time did not separate the arms either, at that load.

**Not measured.** The Steam Deck (RADV, not this lane's device), the S24's Xclipse driver, Windows,
2048, Pure and Omega on any device. Lazily built pipelines that compile after a race build's save are
only written at the next one, or at exit, which a phone's app does not reach.

Safe for determinism: no simulation crate changed.

**Reproducing.** The launch file as above. Off is the line `OAG_PIPELINE_CACHE=0`; a first launch is
`adb shell rm -rf <files>/cache/oag/pipelines` before an unchanged one; the log's
`oag_gpu::driver_cache` debug lines say what was loaded and written. A headless capture needs
`OAG_PIPELINE_CACHE=1`.

### Ranked next cuts

**Steam Deck** (each is a cut of one measured stage; the saving is of the Pulse PSP launch unless
named):

1. **`own_shield`'s hull shells on other threads**: done ("Fifteenth round" below). The Deck has
   not been re-measured; the command is in that section.
2. **Start `race-build`'s stages that do not need the circuit while `race-load` runs**: read, and
   almost none exist ("The sky reflection map is built during `race-load`" below). Both candidates
   need the circuit. On the workstation, `scene: targets and shadow maps` is slow for one input of
   it, the sky map, which is now built beside `race-load`; that this was also the Deck's 0.49 s is
   not verified on the Deck. The command is in that section.
3. **Omega's `race-load` path**: `livery and grid` 1.8 s reads 883 MiB (741 ms in the source) one
   team after another, and `track model` 2.7 s (`gnf::decode::untile_level` 4.9 %, `psp2::build_scanned`
   3.6 % of all samples). Reading the eight teams' hulls on threads, or at Ship Select as the
   circuit is read (Tenth round), is the largest single saving left on Omega (about 1 s).
4. **Omega's loading screen**: 16 to 17 main-thread frames of 20 to 60 ms, and frame 0
   (`launch_race`) 74 to 116 ms on Omega, 75 ms on 2048. Not a regression, but the only loading
   screen that visibly hitches on the Deck.
5. **A first launch costs 27 s** (empty Mesa cache, `race-build` 25 s): a player sees it once. The
   menus now compile the race's pipelines ahead ("A race's shaders compile while the player is in the
   menus" below); on the workstation a cold launch then costs about what a warm one does. Not
   measured on the Deck or a phone.

6. **HD's craft pipelines start compiling at the circuit's staging**: done on the workstation
   ("Sixteenth round" below), -0.47 s cold on HD Fury, -0.8 to -1.3 s on the Deck, a wash on the
   S21 a wash on a first launch before the pass was limited to a cold pipeline cache, -0.68 s
   (3 of 3) after; a launch on a warm cache skips it.
   Pulse needs its hull glow stamp and hull lights moved ahead of the request first; its ceiling
   on the Deck is near 0.09 to 0.28 s, unmeasured.

**Galaxy S21**:

1. **A `VkPipelineCache` kept in the app's files directory** (wgpu `Device::create_pipeline_cache`).
   Measured with a prototype, not wired: second launch 9.1 to 1.8 s on Pulse PSP and 18.6 to 5.0 s on
   HD at 4 workers ("The S21: pipeline workers at 0, 2 and 4, and a persisted pipeline cache" above).
   Size M. The largest cut left on the phone.
2. **Create the pipelines on several threads**: done (the Fourteenth round); on the phone 4 workers
   beat 2 and inline (the same section).
3. **Fewer distinct pipelines on HD (81) and 2048 (47)**: the Eighth round's cut (the stages a draw
   can pick) took Pulse PSP from 85 to 62 and the S21 from 17.8 s to 13.7 s; HD and 2048 were not
   touched by it. At 0.35 s a pipeline on HD, ten fewer is 3.5 s.
4. **2048's `launch:` stage on the S21 is a measuring artefact of the loading screen's GPU
   allocations, not a regression of this drive** (checked below): 174 ms before and 214 ms after
   at the median of twelve and nine launches, 176 against 192 ms when the after APK runs first.
   Nothing to cut here; the stage is the Mali driver's `vkAllocateMemory`.
5. **HD's 2.9 GiB `VmHWM`** and Omega's absence from the phone: the phone has 13 GB free, Omega
   is 46 GB.

**What was not measured, and why.** `race-prefetch`'s own window (above). Omega on the S21 (46 GB of packages, 13 GB free); Pulse PS2 and
2048 were pushed to the phone for this (3.7 and 2.2 GB) and removed after. Pure and 2048 on the Deck's `--drive` route (no confirm line printed;
the recipe is for Pulse, HD and Omega). Audio on: every run is `--no-audio`; the Deck's earlier table
ran audio on and the music fetch is a `race-music` thread of 0.1 to 0.8 s beside the load, off the
path in every table above. A Deck run with a different thermal state or on battery. The S21's
frame time past the first race frame. `perf` call graphs on the Deck (the dist build has no frame
pointers and `--call-graph dwarf` unwinds nothing here, so every Deck profile above is
by thread and by symbol of the sampled frame, not inclusive).

**Reproducing.** (A later build keeps a pipeline cache in a windowed run: delete
`$XDG_CACHE_HOME/oag/pipelines` or `<files>/cache/oag/pipelines` before each cold launch, or set
`OAG_PIPELINE_CACHE=0`.) The Deck runs: the AppImage extracted with `--appimage-extract`, then per cell
`gamescope --backend headless -W W -H H -w W -h H -- env XDG_CONFIG_HOME=<copy of ~/.config/oag>
XDG_DATA_HOME=<dir of symlinks to ~/.local/share/oag/{images,dlc,extracted,keys,mods}>
XDG_CACHE_HOME=<own> XDG_STATE_HOME=<own> RUST_LOG=warn,oag=debug ENABLE_GAMESCOPE_WSI=0
oag-game <image> --no-audio --measure-race-load 2` (grep `race load run [12]: confirm to first
race frame`), the route runs with `--no-intro --drive '<Reading a load from the log's script>;
wait 2000'`, the profile with `perf record -e cpu-clock:u -F 999 -p <pid of oag-game>` on the
unstripped binary (`target/dist/oag-game` of the container build) and `perf report --sort comm` /
`--comm race-load --sort sym`. The S21: the launch file of `docs/tools/android.md` with the
image, `--no-audio --no-intro --measure-race-load 2`, `adb logcat -d` for the `race load run`
lines and `files/state/oag/logs/oag-game.log` for the stage tables, the profile with
`simpleperf record --app org.openantigrav.game -e cpu-clock -f 1000 -g --duration 20` and
`simpleperf report --sort comm|dso,symbol --symfs <dir holding liboag_android.so>`.

Safe for determinism: this section changes no code. The before build is `6edcab6ff` with the
`load_trace` branch and the drive's `wait` step on top, which change no simulation crate.

### Fifteenth round (2026-12-03): the own-shield hull shells are built on a thread each

**Question.** With `graphics.own_shield` on, how much of `livery and grid` does building the grid's
shells at once, in place of one after another on `race-load`, give back?

**Cause.** `perf record -e cpu-clock:u` of a headless `--race --screenshot --ticks 1` (Pulse PSP,
release, own shield on) puts 16.2 % of all user samples (about 0.2 of 1.2 s) in self time of
`oag_livery::own_shield::offset_surface::around`. Each hull's shell reads that hull and nothing
else, while the hull reads before it need `&mut Archives` and stay in order.

**Change.** `oag_livery::load` keeps each hull's `.vex` and, after the grid, builds the shells with
`oag_thread::par_map` (`own_shield::raise`): one thread per hull built (eight on these grids, at
most the grid's size), joined before the load returns, no pool, and one after another in the browser
as before. A slot that wears another slot's craft takes its shell afterwards. The shells' report
lines now follow the grid's other lines.

**Method.** Workstation (24 threads, other builds running: load average 18 to 65, median about 42,
**never idle**), release builds of `e3b8cce49` and of the change, `gamescope --backend headless -W
1280 -H 720` on the real GPU, a fresh profile with only `graphics.own_shield = true`, `--no-audio
--no-intro --measure-race-load 2`, `RUST_LOG=warn,oag=debug`. Fourteen rounds per title (two sets
of seven), the two binaries interleaved with their order alternating. Medians, min to max, ms.

| | `livery and grid`, run 1 | | `livery and grid`, run 2 | | confirm to first frame, run 1 | |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| | before | after | before | after | before | after |
| Pulse PSP | 339 (231-1,089) | **126** (47-217) | 364 | **120** | 1,749 | 1,501 |
| Pulse PS2 | 728 (410-1,594) | **360** (140-560) | 767 | **340** | 2,371 | 2,165 |
| Pure | 326 (192-1,115) | **114** (42-300) | 444 | **103** | 1,588 | 1,178 |

Every one of the 42 paired rounds had a shorter `livery and grid` after (run 1). The confirm-to-frame
columns spread over 2 to 3 s at this load, so read the stage, not the total. With the setting off the
stage is 14 to 16 ms (PSP), 91 to 196 (PS2) and 9 to 29 (Pure) at load 44 to 60, three rounds. **On
this machine the stage is not 0.3 s long on every title**: Pulse PSP gains 0.21 s at this load, and
an idle machine, not measured, has less to give back. The Deck's 0.55 s is the figure the cut was
ranked on.

**Cost.** Peak resident set of a headless `--ticks 1` race (`/usr/bin/time -f %M`, five runs each,
medians): Pulse PSP +4.4 MiB, PS2 +7.3 MiB, Pure +7.6 MiB (the grid buffers of eight shells alive at
once). Frame time cannot move: the shells are byte-identical
(`crates/livery/tests/own_shield_ground_truth.rs`, Pulse PSP, PS2 and Pure) and `--race --give
shield --hold cross --press square --size 960x544 --ticks 400` is pixel-identical before and after
on all three. `just check-web` passes.

**Owed: the Steam Deck.** Two dist AppImages (`just appimage-portable` of `e3b8cce49` and of the
change), a copy of the maintainer's profile with `graphics.own_shield` on, per title three launches
each, interleaved:

```sh
gamescope --backend headless -W 1280 -H 800 -w 1280 -h 800 -- env XDG_CONFIG_HOME=<copy> \
  XDG_DATA_HOME=<symlinks> XDG_CACHE_HOME=<own> XDG_STATE_HOME=<own> ENABLE_GAMESCOPE_WSI=0 \
  RUST_LOG=warn,oag=debug oag-game <image> --no-audio --measure-race-load 2
# grep: 'load stage: livery and grid' and 'race load run [12]: confirm to first race frame'
```

Safe for determinism: `oag-livery` is not a simulation crate and no simulation crate changes.

### The sky reflection map is built during `race-load` (2026-12-03)

**Question** (Ranked next cuts, Steam Deck 2): which `race-build` stages need no loaded circuit
and could start while `race-load` still runs? **Result: no whole stage. The one slow candidate,
`scene: targets and shadow maps`, was slow because of the sky's reflection map, which needs only
the sky and the water tag. That map is now built in row bands on a thread beside `race-load`:
with enhanced water, press to first race frame is 18 to 23 % shorter on Pulse PSP, Pulse PS2 and
Pure on the workstation, and pictures, `race-load` and peak memory are the same.**

**The Deck's table above predates the pipeline workers** (it is `b07b77f1c`), so its `race-build`
stage mix is stale; do not rank cuts off it.

**What each stage needs** (read in `Stage::build_race_stage` and `race::Scene::new`, not
measured):

| `race-build` stage | Needs from the load | When `race-load` has it |
| --- | --- | --- |
| records and targets, race start, replay arming | `setup`, `circuit`, `track_stats` | with the circuit |
| targets and shadow maps | the circuit's probes, behind-glass models, Zone art, post-chain parameters, sky and water tag | after the circuit |
| sky, track shine, caustics; track drawable; collision, pads, gantry | the circuit's models | after the circuit |
| craft; shields, wrecks, plumes; weapon models | the craft and weapon models are read early, but every pipeline and bind group takes the circuit's light (`BuildCacheScope::lit_by` sets override constants from it), Zone art and probe views | after the circuit |
| exhaust, sparks, beams, shadow, post | the flare, noise and ribbon textures, and the chain's scene format | end of `race-load` |
| pipeline compiles | everything above | after them |
| scene attachments | the HUD, countdown and medal art | end of `race-load` |

The craft's pipelines, the other candidate, therefore depend on the circuit.

**The cause.** With `water = enhanced` a mesh sky (Pulse's, Pure's) has no reflection map, so
`mesh::sky_paraboloid::from_mesh` casts 512x256 rays into the dome's triangles on one thread
(18.6 % of the user samples of a headless one-tick Pulse race, `perf record -e cpu-clock:u`).
Setting `weather` or `shadows` instead leaves the stage at 3 to 7 ms. A cube sky (HD's) resamples
its faces on the same thread, whatever the water setting (50 ms of HD's stage). The Deck table
lists `targets and shadow maps` at 397 to 496 ms on the three mesh-sky titles, and not among the
largest stages it lists for HD, 2048 or Omega; that this was the cast is a reading of that
pattern and of the workstation reproduction, **not verified on the Deck**.

**Change.** Both builders work in up to eight row bands, one thread each
(`oag_thread::par_map`; one after another in the browser), and `race-load` starts the build once
the sky and pads are read (`oag_raceplay::load::sky_map`, thread `race-sky-map`), leaving the map
on `Model::sky_reflection`, which the scene already reads first. A circuit with no map to build
starts no thread.

**The overlap in the stage table** (Pulse PSP, enhanced water, one launch of each; start and took
in ms):

```
                            before                      after
stage                       start   took  thread        start   took  thread
sky and pad models          273.3   10.8  race-load     283.5   11.4  race-load
sky reflection map                                      286.4   37.0  race-sky-map
effects library             317.6  112.3  race-load     328.5  110.5  race-load
race-load landed            483.3    2.0  main          489.7    2.2  main
scene: targets and shadows  485.9  267.2  race-build    492.4    1.5  race-build
```

**Method.** Workstation (24 threads, RX 7800 XT, RADV), release builds of `2a7a48bdb` and of the
change, `gamescope --backend headless -W 1280 -H 720`, a private profile (defaults, or `water =
enhanced` in the title's render profile), warm driver cache, `--no-audio --no-intro
--measure-race-load 2`, `RUST_LOG=warn,oag=debug`, six rounds, the binaries interleaved with
their order alternating. Load average 4 to 9 for five rounds and 64 in the sixth. Medians, ms,
run 1.

| | confirm to first race frame, before / after | | `targets and shadow maps` | `race-load` lands at |
| --- | ---: | ---: | ---: | ---: |
| Pulse PSP `16_Track`, enhanced water | 1,245 / **990** | -20 % | 269 / 1 | 482 / 485 |
| Pulse PS2, enhanced water | 1,477 / **1,210** | -18 % | 275 / 1 | 711 / 726 |
| Pure `01_Vineta_K`, enhanced water | 970 / **746** | -23 % | 233 / 1 | 341 / 338 |
| Pulse PSP, defaults | 968 / 969 | none | 1 / 1 | 471 / 477 |
| HD Fury, defaults | 1,653 / 1,597 | -3 % | 50 / 6 | 1,037 / 1,041 |
| Omega, defaults (its loader already has the map) | 3,799 / 3,628 | noise | 4 / 4 | 3,229 / 3,084 |

Run 2 moves the same way (1,072 / 802, 1,335 / 1,069, 902 / 676 on the three water rows).

**The two halves apart** (seven rounds each, load 6 to 23): the row bands alone took the water
stage from 270 to 390 ms down to 36 to 49 ms at that load; starting the map during `race-load`
took the rest (PSP 1,018 to 993 ms, PS2 1,261 to 1,217, Pure 763 to 735). HD over twelve rounds:
1,576 / 1,560, no different.

**Unchanged.** The maps are byte-identical to the serial ones (eight mesh skies and HD Moa
Therma's cube, hashed before and after). Race frames (`--race --seed 7 --ticks 300 --size 960x544
--screenshot`) are pixel-identical (`magick compare -metric AE` 0) on Pulse PSP, PS2 and Pure with
enhanced water, Pulse PSP, HD (both water settings), Omega and 2048; only the commit in the PNG
metadata differs. Peak resident set of a headless one-tick race (five runs each, medians, MiB):
Pulse PSP water 283 / 287, Pure 293 / 296, PS2 368 / 367, PSP default 284 / 284, HD 708 / 709,
Omega 1,564 / 1,565, 2048 497 / 497. `just check-web` passes.

**Frame time.** No per-frame code changed. `--features perf-probe` builds of both
(`CARGO_INCREMENTAL=0`), headless PSP race, `taskset -c 4`: `Scene::render` CPU median 267 and
304 us before, 197 and 297 us after (load 30 to 50, so only "not slower"); the same pipeline sets
(176), buffer writes (10, 62 KiB) and array binds per frame; allocations 1,103 before, 1,086
after at frame 300. The race pass GPU time reads 0.18 to 0.19 ms on both (`--frame-log`, windowed
in headless gamescope). **User instructions per recorded frame** (`(I(OAG_RENDER_BENCH=2001) -
I(OAG_RENDER_BENCH=1)) / 2000`, `perf stat -e instructions:u`, three interleaved runs each) first
read 0.7 to 0.8 % higher (5.91 to 5.92 M against 5.96 to 5.97 M), the same on the default profile
where no map is built, with untouched code compiled differently
(`HullGather::at_tick_with` 0x4c8 bytes before, 0x1fc2 after). That is codegen placement: rebuilt
with `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_INCREMENTAL=0`, it is gone, **5.720 M before and
5.719 M after on the default profile, 5.728 M and 5.731 M with enhanced water** (load 6 to 12).
Wall-clock frame time could not be compared:
both binaries ran 0.83 ms at load 8 and 5 to 8 ms at load 30 to 85.

**Tests.** `sky_paraboloid::tests::a_cast_map_is_the_same_whatever_the_row_split` (a wrong
band offset turns it red) and `a_cube_map_is_the_same_whatever_the_row_split`;
`enhanced_water_ground_truth` asserts the load leaves the cast map on the sky model (dropping the
hand-over turns the water circuits red).

**Not done.** The Deck is not measured. The rest of `race-build` still waits for the whole load:
overlapping it means handing the build the circuit before `race-load`'s tail (effects, HUD,
textures) has run, which `Loaded` as one value does not allow.

**Owed: the Steam Deck.** Two dist AppImages (`just appimage-portable` of `2a7a48bdb` and of the
change), a copy of the maintainer's profile, per title three launches each, interleaved:

```sh
grep -n 'water' <copy>/oag/settings.toml        # the Deck's own setting decides whether Pulse and Pure cast
gamescope --backend headless -W 1280 -H 800 -w 1280 -h 800 -- env XDG_CONFIG_HOME=<copy> \
  XDG_DATA_HOME=<symlinks> XDG_CACHE_HOME=<own> XDG_STATE_HOME=<own> ENABLE_GAMESCOPE_WSI=0 \
  RUST_LOG=warn,oag=debug oag-game <image> --no-audio --measure-race-load 2
# grep: 'scene: targets and shadow maps', 'sky reflection map', 'race load run [12]: confirm to first race frame'
```

Safe for determinism: `oag-mesh` and `oag-raceplay`'s load are outside the simulation crates and
none of those changes.

### Sixteenth round (2026-12-11): HD's craft pipelines start compiling at the circuit's staging

**Question**: if a race's mesh pipelines start compiling inside `race-load`, as soon as their
models and light are read, rather than in `race::Scene::new` after `race-load` lands, does press
to first race frame fall on a cold driver cache, with the frame and the picture unchanged?
**Result: on HD Fury, yes: 0.47 s at the median of 16 interleaved pairs on the workstation, the
same binary with the pass on against off, faster in 13 of the 16, and 0.8 to 1.3 s on a Steam
Deck at every size (13 of 13 pairs), and 0.68 s on a Galaxy S21's first launch (3 of 3). The pass
runs only while the persisted pipeline cache began cold: on a warm one its compiles are reads.
2048 and Omega gain 0.24 and 0.33 s of compile stage. On Pulse PSP the pass does not run, because Pulse rewrites its hulls after it reads them;
asking for the scene's pipelines at the end of the load instead measured nothing on either title.
A warm driver cache, the frame time, the frame's pixels and the race's simulation are unchanged.
The price is peak memory on a cold launch: +160 MiB on HD on the workstation, 10 to 75 MiB on the
Deck, +400 MiB on Omega; +30 MiB warm.**

**What changed.** A mesh pipeline is a function of its model, the scene scope's settings (the
light, foliage, LOD bias, Zone flags, the craft toggle) and the scene target (format, store,
samples, anisotropy). It is not a function of any texture, Zone art or shadow map (the bind group
layouts are fixed and not part of the key).

- `mesh_render::request_pipelines` runs `build`'s pipeline half and stops before the geometry
  upload.
- `BuildCacheScope::detach` hands what a scope asked for, with the workers still compiling it, to
  a scope opened later on any thread (`BuildCacheScope::open_with`); `early_counts` says how many
  of those the later scope asked for.
- `race::scene::early::start_craft` asks on a `scene-pipeline-requests` thread of its own for the
  hulls, the per-slot shield and absorb shells and the weapon bodies, from copies of those models.
- The circuit's staging (`environment::staging`: light rig, fog, bloom, Zone grade) reads no track
  geometry, so it now runs ahead of the track model build; its report lines are put back where
  they were. HD's material LOD bias on the hulls, mine and bomb is set as they are read, not at the
  end of the load.
- The pass runs only where no later load step rewrites those models: not where `hull_lights`,
  `psp_glow_mask` or the PS2's glow rule apply (Pulse PSP and PS2). It runs on HD, 2048 and Omega;
  every one is measured below.
- `Scene::new` opens its scope on what the pass compiled (`SceneBuild::early`), configures it
  through the same `early::Lighting::configure`, and builds every drawable through the same
  `early::Targets` options, so a request matches its drawable by construction. A request that
  misses costs only its compile.
- The `scene: pipeline compiles` wait stays: no frame draws with a pipeline compiling.
- The menus' launch arms the pass through `TextureSink::scene`, inside the kept cache, so a
  pipeline the last race compiled is not compiled again. Headless `--race --screenshot` arms it
  through its capture target. `OAG_EARLY_PIPELINES=0` turns it off.
- The pass runs only while the device's persisted pipeline cache began cold
  (`oag_gpu::driver_cache::warmth`: no file, a file not used, no cache, `OAG_PIPELINE_CACHE=0`).
  On a warm cache its compiles are reads and it would save nothing. The check reads what the
  cache's own loading thread published and never waits for it: a load still running counts as
  cold. "Only on a cold pipeline cache" below has the numbers.
- The web compiles inline as before: no pass (`just check-web`).

The scene build's debug line counts both: `race scene pipelines: N compiled on workers, M read
before they were done; K asked for by the load, U of them used`. HD Fury: K = U = 26 or 27 of 85.
`early_pipelines_ground_truth` holds K = U > 0 on HD and K = 0 on Pulse PSP. Its break-its fail:
without the title gate Pulse PSP asks for 13 pipelines, and with HD's LOD bias set at the end of
the load 7 of HD's 22 requests go unused.

**Measured** on the workstation (RX 7800 XT, RADV), the census route of "Reading a load from the
log" (RACEBOX, LAUNCH, picker, Ship Select, 30 ticks of race; `scripts/vk-census/run.sh` with a
fresh `MESA_SHADER_CACHE_DIR` per cold run and `OAG_PIPELINE_CACHE=0`). Arms per round, rotated:
`off` (this binary, `OAG_EARLY_PIPELINES=0`), `early` (this binary), `base` (main at `f2b3edc40`).
"Paired" is the median of the per-round differences against `off`, the same code but for the
pass. Load averages are those of the runs: other members' test-data runs shared the machine.

| HD Fury, cold (8 rounds, load 14 to 23) | off | early | base |
| --- | --- | --- | --- |
| confirm to first race frame, median | 3,482 ms | 3,175 ms | 3,628 ms |
| paired against `off` | | -300 ms | +268 ms |
| `race-load` landed, median | 862 ms | 946 ms | 850 ms |
| `scene: pipeline compiles`, median | 2,199 ms | 1,813 ms | 2,414 ms |
| peak RSS, median | 1,349 MiB | 1,513 MiB | 1,351 MiB |

With the eight earlier rounds of the same pass (load 22 to 75; the pass was then one of two, its
code the same), 16 pairs: early faster in 13, median -473 ms to the first race frame and -483 ms
in `scene: pipeline compiles`. `race-load` lands 70 to 80 ms later: the staging moved ahead of the
track model, and the pass's requests and its 6 compile workers share the CPU with the load. The
`base` against `off` column (+268 ms at 8 pairs) is the run-to-run noise at this load; a single
pair says nothing.

| warm driver cache (rounds 2 to 7 HD, 2 to 5 Pulse; round 1 primed and dropped) | off | early | base |
| --- | --- | --- | --- |
| HD Fury, confirm to first race frame | 1,127 ms | 1,102 ms (paired -9) | 1,179 ms |
| HD Fury, peak RSS | 930 MiB | 960 MiB | 933 MiB |
| Pulse PSP, confirm to first race frame | 575 ms | 417 ms | 523 ms |

Pulse PSP cold (6 rounds, load 25 to 35): off 2,066, early 2,421, base 3,377 ms; RSS 767 to 772 MiB.
On Pulse the pass does not run, so `early` and `off` differ only in where the staging is read;
every Pulse difference here is noise.

**The peak memory.** Warm, the pass adds 30 MiB: the model copies and the pass's own scope. Cold
it adds 160 MiB. That the rest is the driver's compile memory, now overlapping `race-load`'s own
peak rather than following it, is inferred from the warm/cold split, not measured in Mesa.

**Pixels and simulation.** `--race --screenshot --ticks 300 --seed 7 --size 1920x1080` on Pulse PSP
and HD Fury, base against early: every decoded pixel identical (0 of 2,073,600 differ) and the same
tick-300 state line. The pipelines are the same ones, built earlier.

**What did not help, and was dropped: a pass at the end of the load.** Asking for every mesh
drawable (sky, track, hulls, pads, shells, cockpit, weapons; Pulse 45 to 46, HD 63 to 66, all
used) on `race-load` once `Loaded` is final costs `race-load` 13 to 82 ms and gains only the part
of `Scene::new` before each request. Paired against `off` over 8 rounds: Pulse -20 ms, HD -375 ms,
while `base` against `off` was -351 ms. Within noise on both, so it is not in the code. Asking
earlier than the end needs the models final earlier: the track's glow stamp, caustics, shine and
behind-glass groups, and Pulse's hull glow stamp and hull lights, all run after the circuit's
geometry. That move is the open item.

**Which titles get the pass.** Its switch is Title data (`title.looks.hull_lights`,
`psp_glow_mask` and the PS2's glow rule), not a title branch: `just check-title-branching` and
`check-title-reach` pass.

| Title | Pass | Measured (asked for by the load / used) |
| --- | --- | --- |
| HD Fury | runs | 26 or 27 / all; rows above and below |
| 2048 | runs | 7 / 7; cold row below |
| Omega | runs | 13 / 13; cold row below |
| Pulse PSP | off: `hull_lights` and `psp_glow_mask` rewrite the hulls after they are read | 0 (`early_pipelines_ground_truth`) |
| Pulse PS2 | off: the PS2's glow rule rewrites them | 0 |
| Pure PSP | off: `psp_glow_mask` | 0 |

**2048 and Omega, cold** (workstation, headless `--race --screenshot --ticks 1 --seed 7 --size
640x360`, fresh `MESA_SHADER_CACHE_DIR` and `OAG_PIPELINE_CACHE=0` per run, `OAG_EARLY_PIPELINES=0`
against on, 4 rounds rotated, load 6.6 to 8.5). The headless path has no confirm, so the column is
the stage the pass shortens:

| cold, medians of 4 | `scene: pipeline compiles` off | on | paired | peak RSS off | on |
| --- | --- | --- | --- | --- | --- |
| 2048 (`PCSF00007`) | 1,213 ms | 978 ms | -244 ms, 4 of 4 | 1,022 MiB | 1,050 MiB |
| Omega | 1,254 ms | 890 ms | -330 ms, 4 of 4 | 1,663 MiB | 2,069 MiB |

Omega's cold peak is 400 MiB higher with the pass on, in every round (2058 to 2075 against 1662 to
1666 MiB), against +30 MiB warm: the driver compiling Omega's 13 craft pipelines while `race-load`
holds its own peak. That is inferred from the warm/cold split, not measured inside Mesa.

**Frame time.** `taskset -c 0-5 just bench-render hd --binary <this branch> --tag epc-pin-<arm>-<n>`
with `OAG_EARLY_PIPELINES=0` for `off`, the same binary, interleaved (off on, on off, on off), load 5
to 10:

| HD Fury, on against off | CPU p50 | CPU p95 | frame p50 | GPU p50 | draws |
| --- | --- | --- | --- | --- | --- |
| round 1 | +1.5 % | +2.6 % | +1.4 % | +0.6 % | 620 = 620 |
| round 2 | -3.5 % | -5.4 % | -2.7 % | -0.7 % | 620 = 620 |
| round 3 | -15.4 % | -35.3 % | -14.2 % | +1.7 % | 620 = 620 |

No round is slower beyond the spread of the others: the pass adds no per-frame code, and the
drawables and pipelines are the same ones. A single round swings 15 % on the pinned cores, so the
earlier unpinned pair (+12.5 % CPU p50, with the `on` run at load 28 and the `off` run at 15) says
nothing either way. 2048 and Omega, unpinned at load 3
to 8: frame p50 +0.1 % and -0.7 %, the same draw counts.

**Steam Deck** (LCD, RADV; `just appimage-portable` of `f2b3edc40` as `base` and of this branch as
`early`; HD Fury, the `--measure-race-load 2` command below, `gamescope --backend headless` at each
size, `vsync = "off"` and `frame_limit = "unlimited"`; cold = fresh XDG and Mesa cache plus
`OAG_PIPELINE_CACHE=0`, warm = the same directories launched again; arm order rotated, 5 rounds
at 1280x800 and 1920x1080 and 3 at 3840x2160, load 1.1 to 3.6). Medians, ms:

| HD Fury | base cold | early cold | paired | compiles base / early | warm base / early | peak RSS cold base / early |
| --- | --- | --- | --- | --- | --- | --- |
| 1280x800 | 16,621 | 15,048 | -1,287 (5 of 5) | 13,263 / 11,336 | 2,934 / 2,967 | 1,312 / 1,334 MiB |
| 1920x1080 | 16,337 | 15,542 | -795 (5 of 5) | 12,843 / 11,611 | 3,023 / 3,177 | 1,310 / 1,365 MiB |
| 3840x2160 | 17,158 | 15,964 | -1,133 (3 of 3) | 13,586 / 12,094 | 3,140 / 3,123 | 1,301 / 1,375 MiB |

A cold HD launch on the Deck is 0.8 to 1.3 s shorter at the median, faster in all 13 pairs (-155
to -2,101 ms). Warm, rounds 2 to 5, the paired differences straddle zero with a slight lean
against the pass: median +12 ms (1280x800) and +49 ms (1920x1080), range -243 to +284 ms; at
3840x2160 +155 and -37. In round 1 the two `early` warm runs at 1280x800 and 1920x1080 compiled
for 0.7 s and were 0.8 and 1.0 s slower; our own counts were the same as in later rounds (85
compiled on workers, 26 of 26 used), the cause is not established, and it did not recur in 8
later `early` warm runs. Pulse PSP at 1280x800,
cold: base 14,906, early 14,661 ms, `scene: pipeline compiles` 10,886 against 10,781 ms. The pass
does not run there, so that difference (-127 to -245 ms) comes from the staging moved ahead of the
track model.

```sh
rm -rf <own>/mesa && MESA_SHADER_CACHE_DIR=<own>/mesa OAG_PIPELINE_CACHE=0 \
gamescope --backend headless -W 1920 -H 1080 -w 1920 -h 1080 -- env XDG_CONFIG_HOME=<copy> \
  XDG_DATA_HOME=<symlinks> XDG_CACHE_HOME=<own> XDG_STATE_HOME=<own> ENABLE_GAMESCOPE_WSI=0 \
  RUST_LOG=warn,oag=debug oag-game <image> --no-audio --no-intro --measure-race-load 2
# grep: 'race load run [12]: confirm to first race frame', 'scene: pipeline compiles',
#       'race scene pipelines:' (K asked for by the load, U used)
```

**Galaxy S21** (Mali-G78; dev-CLI arm64 APK of this branch, `OAG_EARLY_PIPELINES=0` for `off`;
the method of "The S21: pipeline workers at 0, 2 and 4", AP at or under 33.0 before each launch;
first launch = the app's `pipelines` cache directory deleted, second launch = the same app started
again; 3 rounds, arm order rotated). Medians, ms:

| | off | on | paired | compiles off / on | VmHWM off / on |
| --- | --- | --- | --- | --- | --- |
| HD Fury, first launch | 11,986 | 11,468 | -487 (+1,613, -939, -487) | 7,401 / 5,700 | 2,154 / 2,190 MiB |
| HD Fury, first launch, `OAG_PIPELINE_CACHE=0` | 17,422 | 17,555 | -69 (-855, -69, +151) | 12,767 / 11,087 | 2,154 / 2,176 MiB |
| HD Fury, second launch | 3,475 | 3,632 | +244 (+422, +244, +157) | 11 / 5 | 2,090 / 2,121 MiB |
| Pulse PSP, first launch | 6,887 | 6,863 | -24 | 3,875 / 3,651 | 972 / 976 MiB |
| Pulse PSP, second launch | 1,633 | 1,578 | -55 | 37 / 16 | 842 / 836 MiB |

On the S21 the pass takes 1.7 s off HD's compile stage but pays for it inside `race-load`: its
workers compete with the load's threads for the phone's cores. `pad models: read` went from
0.69 to 0.72 s (off) to 3.05, 1.16 and 1.31 s (on), and `circuit staging` from 0.89 to 0.93 s
to 3.57, 1.39 and 1.54 s. The net is about 0.5 s in two rounds and 1.6 s worse in the third. With
`OAG_PIPELINE_CACHE=0` the same holds: `pad models: read` 0.73 to 0.76 s off against 1.24 to
1.32 s on, and the first frame within its spread (median pair -69 ms).

The second launch was slower in the `on` arm in every round (+157 to +422 ms). Its pipelines
come from the persisted cache, so the pass could save nothing there. Pulse rows are noise: the
pass does not run there.

**Only on a cold pipeline cache.** The pass now runs only while the persisted cache began cold
(see "What changed"). The same S21 method, rebuilt, 3 rounds rotated, medians in ms:

| HD Fury, S21 | off | on | paired | compiles off / on | asked / used (on) | VmHWM off / on |
| --- | --- | --- | --- | --- | --- | --- |
| first launch (cache deleted) | 12,072 | 11,518 | -676 (-676, -554, -993) | 7,730 / 4,398 | 26 / 26 | 2,142 / 2,154 MiB |
| second launch | 3,401 | 3,563 | +327 (+159, +327, +572) | 32 / 17 | 0 ("began warm") | 2,113 / 2,089 MiB |

The first launch keeps its win, now 3 of 3. On the second launch the `on` arm asks for nothing,
yet it was again slower in all three rounds, by as much as before. So that difference was never
the pass's requests: each second launch here follows a first launch of the same arm, and the
order or the phone's state carries over. Six second launches alternated directly on one cache
file (off, on, on, off, off, on) measured off 3,415, 4,063 and 3,422 ms against on 3,444, 3,529 and
4,514 ms: medians 3,422 against 3,529, with an outlier in each arm and nothing asked for. A
residual of about 0.1 s cannot be told from the noise in that many launches; the code the two arms
then run differs only in arming a thread-local.

Workstation check, HD cold, the census route, load 10 to 11: off 3,421 and 3,434 ms, on 2,827 and
2,710 ms (paired -594 and -724), `scene: pipeline compiles` 2,205 to 2,241 against 1,461 to
1,515 ms, 27 asked for and used; the cache was off (`OAG_PIPELINE_CACHE=0`), so cold.

`early_pipelines_ground_truth::hd_fury_load_asks_only_while_the_pipeline_cache_is_cold` launches
HD twice on one cache directory: the first asks (> 0, all used), the second asks for none. With
the warm check removed it fails (the second launch asks for 26).
`driver_cache::tests::warmth_is_the_file_this_build_wrote_and_never_waits_for_the_load` holds
`Loading` while the load runs, `Cold` without a file or with another build's, `Warm` with this
build's; it fails when `warmth` waits for the load or counts a file not used as warm.

**Pulse's ceiling, per machine.** Pulse would ask for its 13 craft pipelines (the break-it's
count). On the workstation that is 50 to 100 ms of its cold compile. HD's gain is 1.7 to 2.8 times
larger on the Deck than on the workstation (0.8 to 1.3 s against 0.47 s), so the same ratio puts
Pulse's ceiling on the Deck near 0.09 to 0.28 s; unmeasured. On the S21 the HD result says the
gain would compete with the load. Pulse stays unwired until its hull glow stamp and hull lights move ahead of the request.

Safe for determinism: `oag-mesh`, `oag-raceplay`'s load and scene and `oag-game` are outside the
simulation crates; no simulation code changes, and the tick-300 state is the same.

### A race's shaders compile while the player is in the menus

With an empty driver cache 86 to 87 % of a race build is the driver compiling the mesh pipelines
(Pulse PSP, RADV). The pipelines depend on nothing the menus do not know: the title, the circuit and
the settings. So the menus create them, and the race finds them made.

**What is compiled.** Each title carries `race_pipelines.tsv`, recorded from real races by
`scripts/record-race-pipelines.py`: every circuit in a Single Race, a Zone race, a Zone Battle and a
Detonator race, and every craft. A line is one pipeline: the circuits that asked for it, its state and
its overrides. The recorder races with 4x MSAA and the simplified lighting, so a line says by itself
what follows a setting, and `recorded::Settings::apply` puts the player's MSAA, texture filter, scene
precision and lighting back. Water (original, off, enhanced), foliage depth (SCENERY SORT `depth`, or a
stereo view) and our own shield add and remove pipelines of the circuit's content that `apply` cannot
derive, so the recorder races each of them and a line also says under which of the twelve combinations it
is asked for (`recorded::Variant`). The pass compiles only the set for the settings in force. A setting
that changes starts a new pass with the new set. The countdown's 3-2-1 models are compiled the same way;
their lines are marked as drawing into the window, so they take the window's format.

**In which order.** The confirmed circuit's own first; without one, what every recorded race asks for, then
the circuit the RACE page stands on, then what at least half of the title's circuits ask for, then the
crafts'.
2048 starts a race from that page and confirms no circuit, so the page is followed once it has stood
on a circuit for a second (chosen, not measured); running through the circuits starts nothing.

**How it stays out of the way.** One to three threads (a quarter of the hardware's), at a lower
scheduling priority on Linux and Android. The store is locked and the shader parsed there, never on
the frame thread. A race loading, a race on screen, the launcher or another title stops the pass.
A server and the web build have none; a run without a window has one only with
`OAG_PIPELINES_AHEAD=1`, and `OAG_PIPELINES_AHEAD=0` turns it off everywhere.

**None is compiled twice.** A pipeline has one claim (`compile::Claim`). A race that starts early
claims what the pass has not begun, waits for what it is compiling and uses what is done.
`race scene pipelines planned in the menus: N not begun, M still compiling` in the log counts them.

**How a new shader gets in.** Run the script again. A race that asks for a pipeline the recording
lacks still draws and compiles it in its load, so three tests watch:
`every_recording_is_of_this_builds_shader` fails on an entry point or an override the shader no longer
has; `ahead_pipelines_ground_truth` races one circuit of each title and pressing, and an HD Zone race,
and names what the recording lacks (with one line cut from HD's it reports `1 of the 101 pipelines`);
its `a_race_after_the_menus_compiles_nothing` drives Pulse from the menus to a race that builds none.

**Confirm to first race frame, ms**, workstation (RX 7800 XT, RADV, Mesa 26.3.2), scripted menus
without a window, old and new alternating, medians. Cold is an empty Mesa cache and
`OAG_PIPELINE_CACHE=0`. Every pair drew the same pixels.

| Title | Cold, 20 s in the menus | Cold, 1 s in the menus | Warm | Rounds | Load average |
| --- | --- | --- | --- | --- | --- |
| Pulse PSP | 3,351 to 709 | 3,543 to 3,004 | 486 to 426 | 3 | 5 to 9 |
| HD Fury | 4,327 to 1,191 | 4,424 to 3,860 | 1,136 to 1,123 | 2 | 5 to 6 |
| 2048 | 4,983 to 2,366 | 5,011 to 3,889 | 2,481 to 1,595 | 2 | 13 to 34 |
| Omega | 7,300 to 5,389 | 10,037 to 9,650 | 6,834 to 6,881 | 3 | 4 to 5 |
| Pure | 3,693 to 1,094 | 3,713 to 2,758 | 396 to 334 | 2 | 5 to 9 |

A race after 20 s in the menus builds no mesh pipeline on any title. What Omega's load still costs
is its reads and decodes; its warm rows are higher because a warm run leaves the menus after 2 s, before
the circuit is read ahead. After one second the race compiles what is left itself. HD's 1 s case
on a machine whose load climbed from 10 to 30 was 0.7 to 1.2 s slower in three pairs; six pairs at load 6
to 9 were all faster, and with the game held to 8 hardware threads (`taskset`) six of eight were (medians
8,605 to 7,920 ms at load 18 to 42). The scene found 0 pipelines `still compiling` in each of those, so no
race sat waiting for a low-priority thread.

**Menu frames**, 120 Hz in a headless compositor on the same GPU, 14 s from boot, cold, three
alternating rounds per title at load 6 to 26, the first 0.5 s left out:

| Title | p99 off, ms | p99 on, ms | Worst off, ms | Worst on, ms | Worst while compiling, ms |
| --- | --- | --- | --- | --- | --- |
| Pulse PSP | 8.4 | 8.4 to 8.8 | 9.4 | 9.9 | 9.9 |
| HD Fury | 8.4 | 8.4 to 10.0 | 75.7 | 83.8 | 8.6 |
| 2048 | 8.4 to 11.2 | 8.4 to 9.8 | 31.1 | 20.2 | 9.8 |

HD's one long frame a run falls after the compiles and is there without them. Four more rounds at
load 42 to 99 had long frames in both arms, no more of them with the compiles running.

**Memory**: [memory.md](memory.md), "Shaders compiled in the menus". The recordings add 0.60 MB to a
binary (42 KB compressed).

Not covered: Omega's `Zone_3` is not recorded, so its race compiles its programs in its load.

### A first race on a Steam Deck, with the menus compiling ahead (2026-12-27)

**Question.** A player's first race ever on a Deck took 27 s on 2026-12-02. With the menu-time compile
("A race's shaders compile while the player is in the menus"), how long is it now, do the menus stutter
while it runs, and what is left?

**Build and method.** One binary: the portable AppImage (`just appimage-portable`) of `5ed67b08a3`,
which carries the recording re-recorded after the `spot_lamps` override. LCD Deck, SteamOS Game Mode,
AC, headless `gamescope --backend headless` on the Deck's GPU (RADV VANGOGH), `ENABLE_GAMESCOPE_WSI=0`,
`vsync = "off"`, `frame_limit = "unlimited"`, `--no-audio`, `--unlock-all`, render scale 100, mods and
texture packs left out, load average 1.2 to 5.0. A launch is a **cold** one: new `XDG_CACHE_HOME`, new
`MESA_SHADER_CACHE_DIR`, `OAG_PIPELINE_CACHE=0`, a new settings file. The menus are walked by
`--script` (wall-clock taps): main menu, RACEBOX, START, Track Select and Ship Select (2048's RACE page
has no pickers). **"Menu time"** is from the main menu appearing (about 7 s after launch on Pulse and HD,
13 s on 2048, 17 s on Pure; the front end before it also compiles) to the final confirm. The dwell is on
the RACE page. Circuits: Pulse `16_Track`, HD Talon's Junction, 2048 Altima, Pure Vineta K. Two
settings profiles: **default** (a first launch: only the method's keys, `mode = "single_race"`, the
language, the circuit) and **a player's** (a `settings.toml` in use on the Deck, which has `water =
"enhanced"` and `scenery_sort = "depth"` on Pulse and Pure). `OAG_PIPELINES_AHEAD=0` against unset,
three launches per cell, alternating order. The 60 s cell is run only with the pass on, since a cold
launch without it compiles nothing in the menus however long they last.

**Confirm to first race frame, cold, ms** (median of three, min-max):

| Profile, title | Pass off, 20 s | Pass on, 20 s | Pass on, 60 s | Pipelines the load still built, 20 s |
| --- | ---: | ---: | ---: | ---: |
| default, Pulse PSP | 18,093 (17,782-18,324) | **3,314** (3,267-3,404) | 2,690 | 1 |
| default, HD | 31,846 (30,586-32,267) | **14,162** (12,912-14,182) | 12,431 | 32 to 35 |
| default, 2048 | 19,319 (19,209-19,491) | **2,871** (2,844-2,921) | 3,672 | 0 |
| default, Pure | 24,748 (24,149-25,199) | **5,599** (5,358-5,851) | 5,482 | 0 to 2 |
| player's, Pulse PSP | 25,628 (24,944-26,395) | **16,426** (16,338-17,052) | 16,240 | 63 to 64 |
| player's, HD | 29,958 (29,350-30,588) | **12,044** (11,707-12,122) | 12,768 | 32 |
| player's, 2048 | 20,102 (19,770-20,513) | **3,872** (3,747-4,329) | 4,969 | 0 |
| player's, Pure | 27,832 (27,669-28,148) | **16,424** (16,018-16,501) | 16,875 | 56 |

`pipelines ahead` ran at about 2.2 pipelines a second on its two threads: the whole list takes 28 s on
Pulse (63), 37 s on 2048 (81), 38 s on Pure (94) and 48 s on HD (107). After 20 s of menus Pulse had done
56 of 63 and the race built one.

**Verdict.** On default settings a first race starts 4.4 to 6.7 times sooner on Pulse, Pure and 2048,
well under 27 s. The bar written down before the runs was 13.5 s with 20 s of menus on Pulse and HD:
Pulse passes (3.3 s), **HD misses it (14.2 s)** (see "HD again" below)
(below). After 60 s of menus 2048 is slower than after 20 s in both profiles (3.7 against 2.9 s, 5.0
against 3.9 s), unexplained. With the player's settings Pulse and Pure keep about 16 s.

**Holes in the recording on `5ed67b08a3`.** `water = "enhanced"`, `scenery_sort = "depth"` and
`own_shield = true` are not put back by `recorded::Settings::apply` (table below). HD also missed 32 to
35 pipelines on Talon's Junction, the circuit of every HD cell above, which the next part closes.

**HD again, on the lists re-recorded later the same day** (`a0aa30b0e1`, build `795289c`, same method,
player's and default profile):

| Menu time, pass | Default, ms | Player's, ms | Pipelines the load built |
| --- | ---: | ---: | ---: |
| 20 s, off (one launch) | 30,224 | not run | 60 |
| 20 s, on (three each) | **13,607** (13,266-14,387) | **12,187** (12,070-12,708) | 29 to 33, all on the list and not yet begun |
| 60 s, on (three default, one player's) | **2,757** (2,675-2,836) | 2,816 | 0 |

HD at 20 s still misses the 13.5 s bar (13.6 s).
So the 12 s after a full pass was the stale list: with it renewed the race builds nothing and starts in
2.8 s. After 20 s it is still 12 to 14 s for a second reason: HD's list is now 110 pipelines, which two
threads take 50 s to compile, and 20 s reaches 58 of them (two passes, 52 on the RACE page and 6 after
the circuit is picked). Which of the commits between the two recordings staled it was not isolated.

On the workstation (no window, the pass waited out, default settings) `795289c` builds **0** on the 10 HD circuit entries tried: Vineta K, `03_Track`, and Talon's Junction, Modesto Heights, Sol 2 and
Tech De Ra (the last four in both directions).
`ahead_pipelines_ground_truth` races `03_Track`, which built 0 on the stale list too. **Racing Talon's
Junction there (`Data\Environments\Talons_Junction\track.vex`) would have caught it.**

**Uncovered settings, pipelines the load builds after a finished pass** (workstation, `795289c`, one
setting added to an otherwise default profile):

| Setting | Pulse PSP | Pure |
| --- | ---: | ---: |
| render profile `water = "enhanced"` | 40 | 29 |
| render profile `scenery_sort = "depth"` | 8 | 17 |
| both | 52 | 49 |
| `[graphics] own_shield = true` | 7 | 7 |
| a player's whole profile | 59 | 56 |

The last row is the sum of "both" and `own_shield`, so these three settings are all of it. A player's profile also built 0 on HD (the 60 s Deck launch above, `795289c`, Talon's Junction) and on 2048
(the cold cells on `5ed67b08a3`, Altima). Pulse PS2 and Omega were not counted. At the Deck's 2.2 pipelines a second
59 more list rows would be about 27 s of extra background compile (an estimate); rewriting the recorded keys in `apply()` would, as a guess, lengthen it less. Neither was tried, so their menu `p99` is unmeasured.

**The bug found on the way.** The first cold pairs, on the branch before `5ed67b08a3`, gave 26.5 s with
the pass off and 26.8 s with it on (one launch each): `spot_lamps = 0` (`33d0d9d357`) was on every
pipeline of a lamp-less circuit and in no recording, so the menus' pipelines matched none of the race's.
Six of the eight `ahead_pipelines_ground_truth` tests failed there.

**Menu frames.** The per-second `p99_ms` median is 8.4 to 8.5 ms in every cell, on and off. Main-thread
frames over 16.7 ms (`OAG_PHASE_SPIKE_MS`): 0 to 2 a launch in both arms (worst 40 ms on Pulse, 34 on HD,
in both). Two differences in frame intervals: **HD with the pass on has one second with a p99 of 33 to 36 ms
as the main menu opens** (off: 9 to 10 ms), and Pulse's worst second is 12 to 14 ms against 8.7.

**Warm cache, this binary, confirm to first race frame, run 1, ms** (`--measure-race-load 2`, one warm-up
launch, then three; the player's profile with the walks' circuits, so December's circuits):

| Title | 1280x800 | 1920x1080 | 3840x2160 | 2026-12-02 "after", 1280x800 / 1080p / 4K |
| --- | ---: | ---: | ---: | --- |
| Pulse PSP | 2,145 | 2,081 | 2,145 | 3,189 / 3,307 / 3,568 |
| Pulse PS2 | 2,532 | 2,688 | 2,882 | 3,905 / 3,978 / 4,178 |
| Pure | 1,622 | 1,688 | 1,872 | 2,865 / 2,986 / 3,142 |
| HD Talon's Junction | 3,124 | 3,222 | 3,336 | 3,450 / 3,600 / 3,910 |
| 2048 | 3,345 | 3,450 | 3,585 | 3,176 / 3,228 / 3,490 |
| Omega Tech De Ra | 6,541 | 6,598 | 6,378 | 7,592 / 6,862 / 7,062 |

The December figures are another binary and another settings file (the player's profile has changed
since, and texture packs and mods are out here), and these runs had a load average up to 5.0 against
December's 0.5 to 1.2, so read differences as a whole. **2048 is 3 to 7 % slower than December at all
three sizes**; the load may be all of it, and it is not investigated.

**What is left, per title**, from the `load_trace` table (stages on worker threads can run beside others,
so a stage's length is an upper bound on what cutting it brings):

| Title | Cold, default, after the pass | Warm |
| --- | --- | --- |
| Pulse PSP | `scene attachments` 1.6 s (0.27 s warm, so probably driver compile) | `fetch the race music` 0.43 s, `livery and grid` 0.2 s |
| Pure | `scene attachments` **4.2 s of 5.6** (0.17 s warm) | `fetch the race music` 0.26 s, `livery and grid` 0.13 s |
| HD (`5ed67b08a3`) | `scene: pipeline compiles` 11.3 s (stale list, and a pass 20 s cannot finish) | `circuit staging` 1.1 s, `pad models: read` 1.0 s |
| 2048 | `sound banks: read` 1.0 s, `circuit staging` 0.9, `livery and grid` 0.85 | `sound banks: read` 1.6 s, `livery and grid` 1.3 |
| Pulse PS2 | not run cold | `livery and grid` 0.4 s, `fetch the race music` 0.3 s |
| Omega | not run cold | `sound banks: read` 2.9 s, `circuit staging` 2.4 |

**Omega** was not run cold, so neither its menu-time compile nor its recording is checked on the Deck.

Ranked cuts: order HD's list so a race's own pipelines come first, or compile it faster (about 10 s of a first
HD race after 20 s of menus); cover water enhanced, scenery depth and own shield (10 to 13 s on Pulse and
Pure for a player with them); put `scene attachments`' pipelines in the pass (4 s on Pure,
1.5 s on Pulse).

**HD in a race on the Deck, Metropia and Talon's Junction** (`--race --autopilot`, 30 s, first three race
seconds dropped, the player's profile, medians of the per-second `frame-log` values, lowest of three; HD
renders 1920x1080 inside the 3840x2160 window):

| Circuit, window | `gpu_ms` | `frame_ms` | `p99_ms` |
| --- | ---: | ---: | ---: |
| Metropia 1280x800 | 3.34 | 6.07 | 7.53 |
| Metropia 1920x1080 | 4.80 | 7.97 | 9.21 |
| Metropia 3840x2160 | 5.32 | 9.96 | 11.44 |
| Talon's Junction 1280x800 | 2.77 | 5.84 | 7.04 |
| Talon's Junction 1920x1080 | 4.11 | 7.67 | 8.66 |
| Talon's Junction 3840x2160 | 5.08 | 10.14 | 11.37 |

The `frame-log` reports a per-second mean frame time, not a p50.

### The uncovered settings, the countdown and the thread count (2026-12-27)

**Settings.** `water`, SCENERY SORT and `own_shield` are recorded (see above). Every other render setting
was then raced at every value on one circuit each of Pulse, Pure, HD and 2048, comparing what the race
asks for with what the recording and `apply` give: shadows and their resolution, reflection resolution,
bloom, motion blur, reconstruction, trails, weather, glow offset, model and texture detail, render scale,
quake effects, boost zoom, wingtip contrails, advert cards, culling and stereo. Only Pulse stereo (forced
foliage depth) and water `off` on Pure and 2048 asked for anything else, and both are variants. MSAA,
anisotropy, scene precision and circuit lighting are put back by `apply`. Omega was not swept; its
recording carries the same variants (ported), and its race passes `ahead_pipelines_ground_truth`.

**`scene attachments`.** On a cold load it is the countdown: `hud_countdown::StartModels` built the digit
and ring pipelines outside any pipeline scope, one by one on the main thread. Measured on the workstation
with an empty driver cache: 6,641 ms on Pulse PSP and 2,937 ms on Pure (loaded machine, so read the sizes,
not the milliseconds); after the menus it takes 1.0 and 0.4 ms. HD, 2048 and Omega draw no countdown model.
The HUD overlay (about 0.4 s on Pulse) stays outside the pass.

**The thread count stays at a quarter of the hardware's, at most three** (two on a Deck). LCD Deck, HD
Talon's Junction, cold, default profile, 20 s of menus, build `25e9fef10e` with a temporary override of the
count, two to four launches a row. A menu second counts as slow when its `p99_ms` is over 10 ms, of the 23
before the load:

| Pass threads | Confirm to first race frame, s | Slow menu seconds |
| --- | ---: | ---: |
| 0 (off) | 31.8 to 32.2 | 0 to 1 |
| 1 (one launch) | 21.2 | not scored |
| 2 | 13.8 to 14.4 | 3 to 7 |
| 3 | 8.2 to 9.6 | 9 to 12 |
| 4 | 5.5 to 6.6 | 13 |
| 6 | 4.2 to 5.9 | 20 to 21 |

A first HD race under 6 s needs at least four threads, which slows twice as many menu seconds as two, so
the count was not raised. Running the pass's threads under `SCHED_IDLE` was tried with a polling helper
that itself took processor time, so those runs say nothing either way.

**More threads once the menus are gone** is measured but not wired. The race load compiles on
`compile::default_workers` (half the hardware threads, at most 6: four on a Deck). With
`OAG_PIPELINE_WORKERS=7` and the pass on two threads, same Deck runs, HD started in 11.7 and 12.4 s
against 13.8 to 14.4 s in four runs on the default. The worst loading-screen frame over 16.7 ms was 35 and
44 ms against 31 to 37 ms, with 7 such frames a launch against 1 to 3: it dips and does not freeze. Peak
memory in the load grows with the workers ("Fourteenth round"), and no phone or other core count was run.

**The order** puts what every recorded race asks for before the guessed circuit's own. HD Talon's Junction
asks for 89 pipelines, 53 of them in every race, so the order alone gains about nothing at 20 s. Weapon
pipelines are not a tier of their own: the recording cannot tell them apart and every race with weapons
needs them.

**The hitch as the main menu opens** is not fixed, and it comes with the pass: with it off the menu's p99
stays flat. The frame that opens the menu takes 26 to 44 ms either way, and with the pass on that second has
a p99 over 30 ms in some launches and about 10 ms in others. What the pass adds in that second has not been
found.

**Not re-timed on a Deck** with the settings variants and the countdown in the lists: the other titles'
tables above predate them.

### A circuit-only program compiles out of the other pipelines

A circuit's pipelines are told which programs its table carries (`program_codes`, `rate_codes`),
so a program no row names costs them nothing. Craft, sky and weapon pipelines keep every bit so
that models share them, and Tech De Ra's heat haze (program 59), cloud overlay (62) and
`lambert_spec` (63) branches therefore sat in them on 2048, Pulse and Pure. Those three bits are
now cleared where the model's table has no such row (`specialise::late_codes_off_circuit`), for
every non-circuit model with program rows; the rest stay set, so the value is the same for almost
every model. Pipelines whose rows fold anyway (`emissive_rows` or `programs_present` 0) take no
new constant.

RADV shader statistics (`RADV_DEBUG=shaderstats MESA_SHADER_CACHE_DISABLE=true`, a 120-tick
race, RX 7800 XT, 2026-12-27), the craft pipelines that kept the branches, instructions /
VGPRs, with the change to `shade.wesl` reverted, at the change and now:

| Title | Reverted | With the branches | Now |
| --- | --- | --- | --- |
| Pulse | 4533 / 84 | 4701 / 96 | 4538 / 84 |
| Pure | 4568 / 84 | 4736 / 96 | 4573 / 84 |

2048's large craft pipelines are within 3 instructions of reverted. The circuit pipelines keep 2
instructions more than reverted on all three (3202 against 3200).

Whole-race p50 at 1280x720, 3000 ticks, RX 7800 XT, 2026-12-27, nine rounds alternating three
binaries, lowest / median in microseconds. "Before" is `d1b2bce39c`, "branches" is `64490bb86c`
and "now" adds the cleared bits. The load average at the run starts was 6 to 21 (median 11),
so read differences under about 1 % as nothing.

| Title, metric | Before | Branches | Now |
| --- | --- | --- | --- |
| 2048 `gpu_us` | 511.4 / 524.2 | 527.4 / 543.4 | 519.2 / 533.2 |
| 2048 `frame_us` | 1336.1 / 1380.6 | 1357.3 / 1413.9 | 1347.2 / 1387.7 |
| Pulse `gpu_us` | 238.1 / 239.4 | 236.6 / 241.3 | 239.3 / 239.6 |
| Pure `gpu_us` | 162.8 / 163.2 | 164.9 / 165.3 | 162.9 / 163.2 |
| Omega `gpu_us` | 431.1 / 435.7 | 432.9 / 440.5 | 432.1 / 437.1 |
| HD `gpu_us` | 822.8 / 827.3 | 791.6 / 803.1 | 788.8 / 800.9 |

2048 is the one row still above "before" (1.5 to 1.7 % here). Over 39 paired rounds of "before"
and "now" its median difference is +1.1 % with quartiles -5 and +3 %, so the figure is not
resolved. Its pipelines also carry the Tech De Ra branches of program 40 (without them the shader
statistics match "before" within a few instructions), but a build without them did not time
measurably faster, nor did one without the blended sort.

## Reproducing

The scripts that produced every table are under the lane's scratch directory
and not committed; the commands are the `--race --screenshot` and
`--screenshot` runs above, three times each, with `XDG_*` pointed at a
scratch profile.
