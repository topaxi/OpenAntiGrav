# HD's Zone score update: laps cleared, perfect laps and the 2000-point bonus

**Binary:** `ps3-hdfury-eu` `EBOOT.elf`, Ghidra `/hdfury/EBOOT-ps3-hdfury-eu.elf`. Read 2026-12-02
(`pulse-zone-laps` lane), decompile only. The Pulse law this checks is on
[zone-mode.md](../psp-pulse-usa/zone-mode.md), "Laps cleared and perfect laps".

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x00075a70` | function | `SPZone_UpdateScore` | 75 |

`SPZone_UpdateScore` (`0x00075a70`) is called by `SPZone_UpdateRacing` (`0x00076548`) only. It is
Pulse's `Zone_Update` in HD's layout: `+1` score per call (`+0x2de4`), a zone step when the timer
`+0x2e00` reaches the step constant, worth 500 unconditionally (as Pulse's `0x0882f6bc`, wired as `zone::ZONE_STEP_SCORE`) and
500 more when the craft's `+0x6a64 & 0x1000000` is clear (the decompile writes it as
`score = before + 1000`) (`+0x2dda` the perfect-zone count), the stage announcer cues, the top speed in
`+0x2de2`. The lap rows, with `ship = mode->0x13e8`:

```c
if ((ship->0x7001 & 1) && ship->0x7814 > 2) mode->0x2ddc += 1;         // laps cleared
if (ship->0x6a64 & 0x200000) { score += 2000; mode->0x2dde += 1; }       // 0x00075b2c: addi r7,r7,0x7d0
if (ship->0x6a64 & 0x800000) score += 1200;                              // not read further
if (ship->0x6a64 & 0x4000000) { score += 100; ship->0x6a64 &= ~0x4000000; }   // a new speedup pad
```

**Checked, applies:** the same two counters and the same 2000 off the same craft bit as Pulse
(`0x200000`; its HD setter was not read here, the lap update `0x000e4a30` of
[hud-message-triggers.md](hud-message-triggers.md) is the place to look). This build runs HD's Zone on the shared
`oag_race::RaceState`, so the counts and the bonus apply there too. **Not wired on screen:**
HD's Zone results stay `Headline::Unresolved` (`docs/ui/endrace-screens.md`), so the counts
show nowhere on HD yet. The `0x800000` bonus of 1200 is not read and not implemented.

## Omega and 2048 (checked the same day)

- **Omega** (`/omega/eboot-ps4-omega-eu.bin`), `FUN_012b3400` at `0x012b3fac..0x012b3fe4`: `INC word
  [R15+0x30074]` when `ship+0x77e1` and `ship+0x7ff4 > 2`; on `ship+0x71f4 & 0x200000`, `ADD dword
  [R15+0x3007c], 0x7d0` and `INC word [R15+0x30076]`; `0x800000` adds `0x4b0`, `0x4000000` adds 100.
  **Checked, applies**: HD's law byte for byte.
- **2048** (`/2048/eboot-vita-2048-eu-v104.elf`), `FUN_81186862` at `0x81186cdc..0x81186d28`:
  `+0x2b1f4 += 1` when the crossed byte and `ship+0x6e54 > 2`; on `ship+0x60a4 & 0x200000`, the
  score `+0x2b1fc += 0x7d0` and `+0x2b1f6 += 1`; `0x800000` adds `0x4b0`. **Checked, applies.**

Both run the shared `RaceState`, so the counts and the bonus apply on them as built; neither
shows the counts on an end screen.
