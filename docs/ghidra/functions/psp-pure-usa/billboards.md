# Pure's advert pool: a shuffle seeded by the application clock

Binary: `/pure/BOOT-psp-pure-usa.BIN` (USA, `UCUS98612_2.00`), image base `0x08804000`. The pass that draws the
cards, its camera, target and planes are on Pulse's page,
[`billboards.md`](../psp-pulse-usa/billboards.md), "Pure (PSP): the same pass". This page is how a colour slot is
filled, and it is **not** Pulse's law: Pulse steps a fixed counter, Pure a generator seeded from a running clock.
Read 2026-12-26 in Ghidra and in PPSSPP 1.20.4 (fixed-palette build, software renderer).

## Names

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x08860044` | function | `BillboardManager_Construct` | 88 |
| `0x0886011c` | function | `BillboardManager_BuildPool` | 92 |
| `0x088606b4` | function | `BillboardManager_Reset` | 85 |
| `0x08860274` | function | `Billboard_CreateFromColour` | 90 |
| `0x08860508` | function | `Billboard_CreateFromLocation_q` | 65 |
| `0x08860754` | function | `Billboard_ConstructResource` | 80 |
| `0x088e0558` | function | `Rng_SetSeed` | 88 |
| `0x088e0568` | function | `Rng_Next` | 92 |
| `0x088b2d44` | function | `AppClock_Advance_q` | 60 |
| `0x08a8e7c8` | data | `g_billboard_manager` | 92 |
| `0x08a8e7d0` | data | `g_billboard_seed` | 92 |
| `0x08b17c18` | data | `g_app_clock_q` | 65 |

The BOOT is relocatable: Ghidra shows the data references without their base. Addresses above are the loaded ones,
read from the relocated instruction words in RAM.

## The law

- `BillboardManager_Construct` reads the float at `*g_app_clock_q + 0x44` and stores its **raw bits** as
  `g_billboard_seed`, then calls `BillboardManager_BuildPool`.
- `BillboardManager_BuildPool` gathers the `PI004` objects (31 on this disc, in catalogue file order) and seeds the
  generator. `2n` times it takes `r = Rng_Next()` and swaps the entries at `(r & 0xff) % n` and `(r >> 8) % n`.
- `Rng_Next`: `state = state * 0x41c64e6d + 0x3039`, returns `state & 0x7fffffff`.
- `Billboard_CreateFromColour` is Pulse's: the first entry whose type (`+0xa8`, 2 portrait, 3 landscape) matches and
  whose mask (`+0xac`) shares a bit, swapped with the last entry, only for a slot not yet filled
  (`0x08b1fe58[num] == 0`). Entry name `+0x7c`, model path `+0x9c`. All 31 entries' type, mask and path equal the
  catalogue.
- `BillboardManager_Reset` (from `0x0880e030`) frees the pool and builds it again **from the stored seed**, so a race
  restart shows the same adverts.
- `g_app_clock_q`'s object is advanced by `AppClock_Advance_q` (`this + 0x44 += dt`, a write watch). It runs across
  races and menus: it read 1014 in a tour state whose scenery clock
  ([`world-clock.md`](world-clock.md), another object) read 18. **So which advert a slot shows depends on how long
  the program had been running when the circuit loaded.** When that object is created is not read.

## Evidence

**Replay.** For the twelve `tours/pure` save states, seed read from RAM, the law replayed offline from the disc's
catalogue and the circuit's `TrackStartup.xml`, draws included, equals the live pool **31 of 31 on all twelve**
(circuit, seed bits): Vineta K `4472f35d`, Modesto Heights `4473f192`, Chenghou Project `44754b79`, Blue Ridge
`4475da96`, Sinucit `44753a6d`, Citta Nuova `44765ab3`, Sebenco Climb `44771487`, Sol 2 `447778f9`, and the four
Classic circuits (no billboard, `4475faa6`, `4473d7e2`, `44748704`, `44756db0`). The 31 model names read off the
slot objects (`+0x2a0` of the child) all equal the replay's; other slots' objects did not hold the name there.

**Loads.** Citta Nuova walked to twice in one session, by menu, from the loaded tour state:

| Load | App clock at build | Slots 1 to 6 |
| --- | ---: | --- |
| tour state | 985.417 | `advert_006`, `landscape02`, `advert_001`, `advert_013`, `3DPiranaha`, `Harimau\logo2` |
| walk 1 | 1032.334 | `advert_006`, `landscape01`, `eddie_staten`, `advert_010`, `3DPiranaha`, `Harimau\logo2` |
| walk 2 | 1077.118 | `Auricom\flag`, `Qirex\logo`, `advert_001`, `advert_010`, `eddie_coffeeshop`, `Harimau\logo2` |
| restart of walk 2 | 1077.118 (stored) | same as walk 2 |

Both walks and the restart also replay 31 of 31. Variation across loads was shown on Citta Nuova only; no cold-boot
pair was run.

## The card target

A GE list of the Citta Nuova state (two frames): the 32 prims into `0x154000` run with `FRAMEBUFPIXFORMAT` 0
(5-6-5). On 31 of them dithering is **enabled**, with a non-zero matrix that differs between the two frames
(`2468 ace0 2468 ace0`, then `8ace 0246 8ace 0246`). Pulse's card pass has an all-zero matrix. One circuit, one
boot, confidence 80. Ours truncates without dithering (**not reproduced**).

## What ours does

`oag_pure::TITLE.adverts` is `ColourPool::Seeded`: `oag_tables::billboard_pool` runs the law above over the disc's
catalogue (2026-12-26). The seed is presentation only, no part of `World` or a state hash
(`oag_raceplay::adverts::pool_seed`):

- It is the seed the race drew its field from (`Options::roster_seed`), mixed with the circuit's entry name. That is
  new at each launch from the menus, kept by RESTART RACE and RACE AGAIN (which draw a new world seed over the same
  field), the same for every player of a network race, and written in a replay. A network race outside a Tournament
  has no field seed of its own and takes the server's race seed: drawn per race by the online lobby and per hosting
  by a LAN host, and fixed at `--seed` (default 1) on an `oag-server` run by hand, which repeats its adverts. The original's clock is not
  reproduced: the draw is a fresh one, not the one the original would make at the same uptime.
- A Tournament's legs share the field seed and differ by the circuit name. A circuit raced twice on one field seed
  would repeat its adverts.
- `--race` and headless runs ride the fixed `SEED`, so a capture without a flag is the same every run.
- `--advert-seed` imposes the original's (`docs/tools/oag-game.md`). `psp-pure-pair.py` records it as
  `original.advert_seed`; `scripts/pure-advert-seeds.py` reads it from an older pair's save state.

**Against the original** (2026-12-26): at each circuit's seed read from RAM, 41 of the 41 colour slots ours draws on
the eight circuits with any name the original's advert (the original fills a 42nd, Vineta K slot 4, which no quad of
ours shows). Citta Nuova at both loads and Sebenco Climb are held by `billboard_adverts_ground_truth`,
`pures_seeded_pool_draws_what_the_original_showed`. Over 97 Pure pairs re-rendered with their states' seeds (87 race
pairs carry one), against the same binary on Pulse's counter, 22 improve in mean grey difference and none worsens
(summed 590.2 to 580.9).

**2048 and Omega** draw adverts through HD's pass with `ColourPool::None`; their pool order is unread, and Pure's
law is not assumed for them. **HD**: its pool order is unread. **Pulse PS2**: its shuffle is unread; Pure's result
says nothing about it.
