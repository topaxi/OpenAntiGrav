---
status: measure
titles: [pulse, pure]
updated: 2026-12-26
summary: "The PSP program takes 17.9 MB of memory; unused readers and rarely run code are still in it, neither cut nor built for size"
size: M (40)
difficulty: medium (40)
---

# The PSP program carries code no PSP race uses

Every byte of the program comes out of a race's free memory. A smaller program helps every PSP model,
and it is the first step towards the PSP-1000
([its thread](the-psp-1000-has-half-the-memory-a-race-needs.md)). It comes after the menus and the
weapon effects, together with the speed work.

## Open

Measured 2026-12-26 on one build of `ports/psp/race` with `size -A` and `nm -S -C`: `.text` 11.8 MB,
`.rodata` 2.1 MB, `.bss` 3.3 MB, 17.9 MB in all with the unwind tables (0.5 MB). Of `.bss`,
`gu::PAIR` is 2 MB and `gu::LIST` 1 MB; how much of the list a picture fills is not measured.

Code by the crate or type in the symbol's name, so a generic function counts for whichever name
matches first (order of the rows):

| Code | KB | Used on a PSP? |
| --- | ---: | --- |
| SVG drawing (`resvg`, `usvg`, `tiny-skia`, `filtra`), through `oag-hud` | 1,014 | not checked which picture asks for it |
| glTF and our track format (`gltf`, `oag-trackfile`), through `oag-mesh` and `oag-raceplay` | 916 | no custom track loads there today |
| Mods (`oag-mod`) | 440 | no mod loads there today; mods without code are wanted later |
| TOML | 988 | yes: settings, records, menu; `toml` itself is built at `opt-level = "z"` |
| ZIP and its unpackers | 369 | not checked |

The translation files are linked whole: `strings/*.toml` 280 KB and `strings/disc/**` 561 KB, 362 KB
of it HD's and 2048's, which no PSP opens.

**Optimization hints** (`#[optimize(...)]`, stable since Rust 1.101):

- `optimize(speed)` does nothing here: the program is built at `opt-level = 3`
  ([`docs/tools/releases.md`](../../docs/tools/releases.md)).
- `opt-level = "s"` for the whole program is slower. On 07 by the model a step went from 10,692 to
  11,220 us and a picture from 8,114 to 10,726. For the simulation crates alone it is within the noise
  ([`docs/psp/original-frame.md`](../../docs/psp/original-frame.md), "After the savings").
- `optimize(size)` on rarely run functions of ours only: **not tried**. The largest candidates are
  `Race::start` (115 KB), `load_race_sounds` (79), `n3ds_drive::shell::load` (77), `play::menu` (72),
  `read_sim` (64) and `load_hud` (60). Expected gain 1 to 2 MB at most (a guess).
- A dependency takes no attribute from us; it has its own `[profile.release.package.<name>]` row.

## Next Steps

1. Find what keeps SVG, glTF, the track format and ZIP in the program, and put each behind a feature
   that the desktop has on by default and the PSP leaves out. Keep mods without code possible later.
   Leave out the strings of titles the port cannot open.
2. Mark the rarely run functions `optimize(size)`. Compare size, a step and a picture on 07 and 03
   before and after; state hashes must stay equal.
3. Measure how much of `gu::LIST` a heavy picture fills.
4. Only if it is still too large, split the program (the other thread).

`msrv` is 1.100: an attribute in a shared crate waits until it moves to 1.101.
