# Texture compression: BC pass-through and the ASTC re-encode

Every block-compressed texture a disc ships is BC: HD's and Fury's `.gtf` are DXT1/3/5
(`docs/formats/gtf.md`), 2048's `.gxt` carry UBC1-3, Omega's `.gnf` BC7. **No disc authors ASTC**:
it was standardised in 2012, after both consoles' GPUs shipped.

## Three outcomes of one upload

`oag_mesh::mesh_render::texture::upload` is the one place a `ModelTexture` reaches the GPU. For a
block texture it does one of three things, chosen by the device's features:

| Device | Setting | Upload | Memory against RGBA8 |
| --- | --- | --- | ---: |
| `TEXTURE_COMPRESSION_BC` (every desktop GPU, Apple Silicon Macs) | any | the disc's own blocks, unchanged | 1/8 (BC1) or 1/4 |
| no BC, samples ASTC LDR (phones: Mali, Adreno, Apple's iOS GPUs) | `auto` (default) or `astc` | the picture and box-filtered mip chain below, re-encoded as ASTC 4x4 | 1/4 |
| no BC, no ASTC; or `original` on any device without BC | any | decoded to `Rgba8Unorm` with the box-filtered mip chain | 1 |

The device descriptor asks for `TEXTURE_COMPRESSION_ASTC` **only on an adapter without BC**
(`mesh_render::device`), so a desktop device is requested exactly as before. The re-encode is
**hardware's, not a platform's**: the rule is the two features, on any operating system.

The ASTC row is this project's own transform of its own already-decoded output, not new
content: the texels going in are the ones `original` uploads, and what changes is the GPU memory
format and a small loss. It is closer to `mip_chain`'s box filter than to a stand-in asset.

## The setting

`[graphics] texture_compression = "auto" | "original" | "astc"`, the TEXTURE COMPRESSION row on
the graphics page (`OAG_GRAPHICS_TEXTURE_COMPRESSION`). Default `auto` (2026-12-04, the
maintainer's decision). Global rather than per title, because the device is. Read by the next
race load.

**`auto` follows the hardware**: ASTC on a device that lacks BC and samples ASTC, nothing to do
elsewhere. It is decided by the two device features, never by a platform or device name. `auto`
and `astc` therefore do the same on every device today; `auto` records that the player has not
chosen, so a later change to the rule reaches them. The row shows it as `AUTO (ASTC)`
(`OAG_GRAPHICS_TEXTURE_COMPRESSION_AUTO`), true wherever the row is shown. `auto` is not
resolved when the setting is applied (`texture_cache::apply` runs before any device exists):
both open the cache, and `astc::active_for` lets only a device that takes ASTC use it.

**A settings file written before `auto` keeps `original`.** Every load writes the file back
complete, so a file from 2026-11-26 to 2026-12-04 says `original` whether or not the player
chose it, and it cannot be told from a choice. There is no migration (nothing is released);
such a player picks `auto` in the row, or removes the key.

**The row is shown only on a device that takes the re-encode** (`oag_game::texture_cache`). A
boot builds its menu before the window and device exist, so the row is kept while no device was
asked for and trimmed in `App::open_with` the moment one is; a live rebuild (language, mods) and
the `--menu-page` capture trim it in `menu_tree::finish_definition` and `capture::menu_page`. On a
device with BC the setting is inert whatever the file says: `astc::active` checks the
device, not the setting alone.

## The encoder

Arm's `astcenc`, vendored and compiled by the [`ctt-astcenc`](https://crates.io/crates/ctt-astcenc)
crate (0.6.1; the binding is MIT OR Apache-2.0 OR Zlib, astcenc itself Apache-2.0). No binary
download and no `unsafe` in this tree: the crate builds the C++ with `cc`, selects an ISA variant
at run time (SSE2/SSE4.1/AVX2, NEON on aarch64) and exposes a safe `compress`. Its build script
supports x86_64 and aarch64 only. **The encoder lives in `oag-game`** (`texture_cache::astcenc`)
and is injected into `oag_mesh::mesh_render::astc` (`astc::Encoder`, a name, a preset and a function
per level), which holds the cache and the upload and links no C++: anything that links `oag-mesh`
without the game, the server in the workspace's unified test build above all, would otherwise need
the C++ runtime (`server_libs` caught it). The web build has neither; an architecture astcenc does
not build for has the cache but no encoder, and the setting stays off there.
On Android, `cc` links the NDK's `libc++_shared.so` for the C++, which the APK did not carry (the
app failed to load with `dlopen failed: library "libc++_shared.so" not found`); `scripts/build-apk.sh`
copies it beside `liboag_android.so`. Linking `c++_static` instead left `libc++abi` unresolved.

- **Block 4x4** (8 bits a texel) by constraint: a compressed texture's base must be a whole number
  of blocks, and 6x6 (3.56 bits) divides no power-of-two side. A base that is not a multiple of 4
  stays RGBA8.
- **Profile `Ldr`, format `Astc { B4x4, Unorm }`**: linear, like the `Rgba8Unorm` it replaces
  (ADR-0020); an sRGB profile would shift every texel.
- **Preset `medium`** (60 on astcenc's scale), chosen by the measurement below.
- Output is ISA-dependent (`ASTCENC_NO_INVARIANCE`): two machines may write different, equally
  valid entries. A test checks quality, never encoded bytes.

### Choosing the preset

`astc_quality_ground_truth` (a sweep, `OAG_SWEEP=1`), base levels against our RGBA8 decode, one
host thread (Ryzen 9 7900):

| Circuit | Preset | Textures | PSNR median | worst | texels > 2 levels off | max error | encode |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| HD Vineta K (track, sky, craft) | fast | 359 | 54.5 dB | 34.0 dB | 14.5 % | 120 | 13.2 s |
| HD Vineta K | **medium** | 359 | 56.1 dB | 35.8 dB | 11.1 % | 63 | 34.8 s |
| HD Vineta K | thorough | 359 | 56.7 dB | 35.8 dB | 10.7 % | 54 | 80.5 s |
| Omega Tech De Ra (BC7) | medium | 199 | 52.6 dB | 36.3 dB | 3.0 % | 71 | 433.9 s |

`fast` halves the time but doubles the largest error; `thorough` costs 2.3 times `medium` for
0.6 dB. Medium agrees with the earlier offline `astcenc` 5.7.1 command-line run on Vineta K's 341
circuit textures (median 56.2 dB, `docs/tools/android.md`, "HD's textures as ASTC"). Omega's BC7
textures are larger (1.4 GiB of blocks on Tech De Ra) and take 12 times as long to encode.

Pulse, Pure and the PS2 pressing ship no BC textures (`Texels::Rgba8` and `Texels::Chain`), so
the setting changes nothing there.

## The cache

`<cache dir>/oag/textures` (`data/cache/textures` in a checkout; the app's cache directory on
Android, `oag_source::cache::default_texture_cache_dir`). One file per texture,
`<sha256>.astc`: an 8-byte magic, the level count, and each level's length and blocks. The key is
SHA-256 over the source level's blocks, its block format, size and level count, the ASTC block
size, the preset, the encoder build and a format version (`astc::Key::of`), so a change to any of
them is a miss, never a stale read. An entry whose header or level sizes do not match what the
upload expects is treated as absent. Files are written whole or not at all
(`oag_io::write_bytes`). Deleting the directory is always safe.

**How it fills.** A load that finds an entry uploads it. One that does not uploads RGBA8 as
`original` would and queues the texture (its source blocks, at most 128 MiB waiting at once) for
**one** background thread, `astc-encode`, which decodes, builds the same mip chain, encodes every
level and writes the entry. So the first race on a circuit draws RGBA8, the next finds the
entries the thread finished, and the queue never holds decoded texels. Nothing runs on the render
or load threads but a hash and a file read per texture.

The loader report says what a race got (`debug`, after the race builds):
`astc: N texture(s) uploaded as ASTC 4x4 from the cache (X MiB), M as RGBA8 and queued for encoding`,
and the thread logs `astc: encoded N texture(s) into DIR in T s` each time its queue drains.

## Measured on the Galaxy S21

2026-11-26 (`astc-optin`), release `dist` APK (`OAG_APK_DEV_CLI=1 OAG_APK_PROFILEABLE=1 just apk
--arm64-only`), HD Vineta K forward, render scale 25, REFLECTION RESOLUTION `auto`, `--race
--autopilot --seed 1 --no-audio --no-intro --frame-log`, every run started at AP 33.0 C, medians of
racing seconds 15 to 140 (the `docs/tools/android.md` protocol), process GPU memory from Perfetto's
`android.gpu.memory`. Separate runs in the order listed:

| Run | Frame ms | p99 ms | Scene GPU ms | GPU memory (process) |
| --- | ---: | ---: | ---: | ---: |
| `original` 1 | 27.25 | 41.2 | 7.37 | 2.64 GB |
| `astc`, cold cache | 29.91 | 45.1 | 8.32 | 2.55 GB |
| `astc`, 97 of 819 uploads still missing | 29.39 | 42.9 | 7.05 | 1.61 GB |
| `original` 2 | 31.42 | 48.8 | 8.67 | 2.66 GB |
| `astc`, full cache | 28.22 | 40.4 | 6.90 | 1.61 GB |
| `original` 3 | 30.28 | 44.2 | 8.39 | 2.61 GB |
| `astc`, full cache | 28.29 | 40.5 | 6.84 | 1.59 GB |

- **GPU memory: 2.61-2.66 GB to 1.59-1.61 GB, about 1.0 GB less**, every run; 202 MiB of ASTC entries
  replace the RGBA8 of 819 uploads (414 distinct textures).
- **Scene pass: 6.8-6.9 ms against 7.4-8.7 ms; p99 40.4-40.5 ms against 41.2-48.8 ms.**
- **Frame: 28.2-28.3 ms against 27.3-31.4 ms** (median of the three `original` runs 30.3): about 2 ms
  faster against the median, but the first `original` run was faster than either `astc` one, so the
  frame gain is within this phone's run-to-run spread and is not claimed beyond "no slower".
- **While the cache fills, the frame is slower** (29.9 ms on the cold run): the encoder thread takes
  one big core. The first race on Vineta K wrote 365 entries before the run was stopped at 200 s; the
  second wrote the last 49 in 29.3 s. So a circuit takes about one race of background encoding, and
  every later race finds it whole. 414 entries take 108 MB of the phone's storage.
- **The picture**, read off mid-race captures at the phone's own size: no blocking, banding or colour
  shift visible on the track, the dome's lattice, the craft or the HUD (the offline numbers above
  are the measured loss).

**APK size.** astcenc adds 220 symbols, 162 KB, to the 30.5 MB `.text` of `liboag_android.so`, and
the APK now carries the NDK's `libc++_shared.so` (1.8 MB, about 0.6 MB compressed).

## The default on a fresh profile (S21)

2026-12-04 (`astc-auto`), release arm64 APK of `50365154c` without `dev-cli`, installed over the
previous build. The phone's profile, replays and texture cache were moved aside, so settings were
fresh (`texture_compression = "auto"` written, nothing chosen). HD Vineta K, launch file
`--race --track /data/environments/01_vineta_k/track.vex --autopilot --no-intro --no-audio
--frame-log`, default render settings. **Load** is the log's `oag run start` line to the first race
frame (`frame-log size change on race`). The app was force-stopped between runs, so every run
compiled its 100 pipelines with no persisted pipeline cache. One run each:

| Run | Start, battery C | Load s | `astc:` report |
| --- | ---: | ---: | --- |
| 1, `auto`, empty texture cache | 27.9 | 15.3 | 0 from the cache, 499 as RGBA8 and queued |
| 2, `auto`, cached | 32.0 | 12.3 | 499 from the cache (125.5 MiB), 0 queued |
| 3, `original` set by hand | 32.0 | 12.5 | no line |
| 4, `auto`, cached | 31.9 | 13.1 | 499 from the cache (125.5 MiB), 0 queued |

- **The encoder wrote all 417 distinct textures in 227.0 s** on its one thread (battery 39 C after
  it). That is longer than run 1's race: its three 32 s laps ended about 100 s after the first
  frame, so about half the encode ran behind the finished race, with the app left open. Run 2
  missed nothing, so the 128 MiB queue cap dropped nothing here. 417 entries take 108 MiB of
  storage.
- **Frame while it encodes**: median `frame_ms` of racing seconds 6 to 19 was 78.4 in run 1
  against 71.8 and 69.3 cached and 73.4 `original`. Weak evidence (one run each, run 1 started
  4 C cooler, these default render settings are far from the phone's frame budget); it agrees in
  direction with the slower cold run under "Measured on the Galaxy S21".
- **A cached load is no slower than `original`** within the 0.8 s the two cached runs differ by.
- **Open:** run 1 took 2.2 to 3.0 s longer. It differs in two ways (the encoder running beside
  the load, and the first launch after an install), so the cause is not isolated. A run with an
  emptied texture cache that is not the first after an install would separate them.
- The menu row reads `AUTO (ASTC)` on the phone, and a mid-race capture showed no blocking or
  banding.

## Known limits

- **The first race on a circuit is not slowed at load, and is now the default path.** A miss
  uploads RGBA8 and queues the encode, so the load never waits for the encoder; the cost is one
  busy core and RGBA8 memory until the next load. Omega's BC7 encode took 12 times as long as
  HD's on the host (table above) and is not measured on a phone.
- **Wipeout Zone's two-stage arrays** (`mesh_render::zone::layered`) copy the inner and outer
  stage into one array and need matching formats. While the cache is still filling, one stage can
  be ASTC and the other RGBA8; the copy then draws the inner stage on both sides of the transition
  sphere and warns, until the next load finds both entries.
- The per-model texture census (`texture::log_census`) prices the `astc` path's textures as RGBA8
  on the windowed `--race` route, where textures are uploaded at scene build; the `astc:` line
  carries the ASTC bytes.
- The cache has no size cap. An HD circuit's entries are about a quarter of its RGBA8 texture
  memory; see the table above.
