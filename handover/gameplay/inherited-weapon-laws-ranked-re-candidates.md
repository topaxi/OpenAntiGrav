---
status: re-first
titles: [pure, hd, 2048, omega]
updated: 2026-12-25
summary: "Ranked list of weapon laws inherited from Pulse or HD: the fire law (Pure read: same as Pulse) on the other titles first, then 2048 LeachBeam"
---

# Weapon laws this engine inherits from Pulse or HD, ranked for reading

2026-10-19, lane `weapon-lineage`. The matrix is
[`docs/gameplay/weapon-lineage.md`](../../docs/gameplay/weapon-lineage.md); this
thread ranks its **inherited** cells that decide play. The ranking signature is
the one that cost a day on 2026-10-19: *a number HD, 2048 or Omega authors very
differently from Pulse, spent by a Pulse law nobody has read on that title*.
A value diff of the race tables (Pulse EU PSP and PS2, Fury `DATA00`, 2048's
`_Race_2048`, Omega's two copies, 2026-10-19, confidence 90; the fields and the
commands are in `docs/formats/weapon-stats.md`, "The race tables compared across titles") found **every weapon block equal
to Pulse's across Pulse, HD and Omega except the ones below**; so the risk is
not in the numbers, it is in what spends them.

## Open

Ranked, most play impact first. Each names what would settle it.

1. **The fire law on Pure, HD, 2048 and Omega.** **HD read 2026-11-03** (`hd-fire-law`,
   `ps3-hdfury-eu/weapon-ai-fire.md`, `WeaponAi_DecideFireOrAbsorb` at `0x000f9a18`, 80): same
   gates and rate tables as Pulse, **differs** in a per-step time scale `dt * 30` (0.5 at 1/60: HD
   fires at half Pulse's per-step chance), the `AllWeapons` multiplier (`0.9 / 0.9 / 1.0`),
   Eliminator `use * useScale[difficulty]` instead of `* 5`, and an unread Eliminator flip block.
   **Wired 2026-11-03** (`hd-fire-law-wire`, items 1 to 3; HD, 2048 and Omega by inheritance labelled so; the flip block is not). HD's projectile count rose in the seed-1 ground truth (110 to 157; 12 seeds 1149 to 1037, 0.90): spend is pickup-limited, the per-decision chance is 0.45. Omega's unsuffixed table has no `EliminatorAIStats` row; **read 2026-11-03** (`omega-eliminator-fire-reader`, `ps4-omega-eu/weapon-ai-fire.md`): Omega's loader defaults scales to `1.0` and flips to `0`, so its Eliminator fires unscaled, not silent and not Pulse's `x5` (**wired 2026-11-03**, `omega-eliminator-fire-wire`: `OpponentFire::OMEGA`, Omega Eliminator seed-1 projectiles 108 to 86; 2048 inherited). Open: the game-mode object's `+0x290 / +0x294 / +0x550` and the PS4 `rand()` width. Still open: a live
   breakpoint count on `0x000fb928` / `0x000f9a18` (cadence and `dt`; the static read says every
   step, `dt * 30`), which `weaponaistats.xml` copy HD loads (`DATA00` has the Eliminator row,
   `DATA02` not: item 3 of the page's wiring list depends on it), ~~2048's own decision code~~ **read 2026-11-03** (`2048-fire-law`, `vita-2048-eu-v104/weapon-ai-fire.md`, `0x811d59b0`, 80): same as Omega term by term, nothing to wire (open: what writes the game-mode object's `+0x1e0 / +0x1e4 / +0x43c`, the Vita `rand()` width). **Pure read 2026-11-03** (`pure-fire-law`, `psp-pure-usa/weapon-ai-fire.md`, `WeaponAi_DecideFireOrAbsorb` `0x08931964`, 85): same as Pulse (gates, rate table, cadence, no `dt` scale, no `AllWeapons`), and no Eliminator branch, so `Weapons::elimination` is not read by it; nothing to wire, `OpponentFire::PULSE` is right. The absorb half's cadence is
   every step on both (read).
2. **LeachBeam on 2048 and Omega.** 2048's own table authors `repair="30.0"`,
   fifteen times HD's 2.0 (HD and Omega's HD-named copy: 2.0). The per-trip law
   is HD's, carried by inheritance, and `energy_multiplier` is applied on the
   first trip only (2.0 here, 50 on Pulse). A 15x `repair` through a law no one
   has read on 2048 is the same signature as the bug. Settles it: 2048's
   `LeachBeamManager` update on Vita3K (the memory-poll recipe in
   `docs/reverse-engineering/vita3k-capture.md`) for the transfer per trip and
   what `repair` does to the shooter's shield. Omega is not checkable here.
3. **Quake speed per class on HD, 2048 and Omega.** Their tables author
   `venomspeed 1.0 / flashspeed 1.1 / rapierspeed 1.3 / phantomspeed 1.5`
   (2048 and Omega add `superphantomspeed 1.5`) on the Quake, which Pulse's
   authors none of; `QuakeStats` decodes no such field, so a Quake there
   travels at this engine's fixed rate whatever the class. Settles it: HD's
   `QuakeManager` update, whether the four numbers multiply the speed.
4. **`slowdown_time` on 2048.** Every weapon's is half Pulse's and HD's
   (Rocket 0.4 against 0.8, Plasma 0.7 against 1.3), against an unchanged
   global `slowdown_limit` of 1.3. `Ship_AddSlowdown`'s stacking law is Pulse's
   and unread on 2048. Settles it: the Vita3K poll of one hit's timer.
5. **`SuperPhantom` on 2048 and Omega.** Both author a `superphantomspeed` on
   Rocket, Missile, Plasma, Shuriken and Quake, and Omega a fifth `<Pickupodds>`
   class; `Weapon` decodes neither, so a SuperPhantom race flies those weapons
   at an unknown speed. Whether the class reaches the weapon table at all is
   unread (`vita_2048_original_ai_ground_truth.rs` lists the class for the AI).
6. **Cannon on HD, 2048 and Omega.** `recharge_time` (HD 0.5; 2048's
   `slowdown_time` is 0.05 against 0.1) and the Detonator's rebound and
   recharge fields are authored and unread; HD's Cannon is a muzzle flash, not
   a round, which the visual wiring knows and the law may not. Settles it:
   `CannonManager_Construct`'s update.
7. **Mine and Bomb on HD.** `Mine.slowdown_time` 0.10 against Pulse's 0.16 and
   the Bomb's `number_of_shots_to_destroy` (1). Low risk, cheap to read.
8. **Weapon cue sites on HD, 2048 and Omega.** Pulse's cue reading applied to
   them on a bet; confirmed on Pure for eight of nine race cues
   (`psp-pure-usa/rocket-and-collision-fx.md` and siblings). Settles it:
   a bank-by-bank `oag-wad sounds` census plus the trigger sites.
9. **Stale comments found while building the matrix** (not RE, a `.rs` lane):
    `Weapons::elimination`'s doc and the Pure and HD `lib.rs` comments say
    nothing opens the Eliminator table, but `load_weapons` has since
    2026-09-08; `WeaponModels::bomb_blast_pulse`'s doc says HD's Bomb
    detonation is unread, and `bomb_blast_hd` has drawn it since 2026-10-07.
11. **2048's HD and Fury events read the `_2048` weapon tables.** The program's HD managers
    write table index 0 (`SpArcadeRaceManager_Construct`) and 1 (`SPEliminationRaceManager_Construct`),
    HD's unsuffixed pair; the other HD managers' values and the load order are still to confirm
    (`docs/ghidra/functions/vita-2048-eu-v104/camera-shake.md`, "Which table"). Wiring it changes
    those races' slowdowns, LeachBeam repair and pad odds.

Not ranked, because the matrix says `?` and a census would settle it first:
Omega's Turbo, Shield, Autopilot, Shuriken and Repulser (no constructor or
`.cpp` tag found), and every 2048 weapon constructor.
10. **How long a picked-up Shield lasts in 2048's own modes.** The start at
   `0x8120eaae` reads the ship's `ManualShieldStats` `life_time` (3) outside
   `GameMode_IsHdLineage`, where `weaponstats_Race_2048.xml` authors `time="5"`
   (static, 60; `docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "The HUD").
   Ours always takes the table's. Settles it: a Vita3K poll of the pickup slot's
   `+0x1b8` after a Shield in a 2048 campaign race.

## Next Steps

1. Start at 1 or 2: the first changes every title's opponents, the second is
   the cheapest to prove (one Vita3K poll of one beam).
2. When any item lands, change its cell in the matrix to **M** in the same
   change; `just check-weapon-lineage` catches only the checked axes, so the
   aspect tables rely on the lane doing it.
3. Delete this file, and its `HANDOVER.md` line, when items 1 to 8 each have
   an **M** cell or a recorded negative.
