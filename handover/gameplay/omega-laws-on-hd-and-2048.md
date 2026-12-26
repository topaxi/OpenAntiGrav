---
status: ready-to-wire
titles: [hd, 2048]
updated: 2026-12-26
summary: "2048 has all six of Omega's measured craft laws and HD three of them, read with addresses; none is wired on either"
size: M (60)
difficulty: medium (55)
---

# Omega's craft laws that HD and 2048 have too

Read in both executables on 2026-12-26, nothing wired. Addresses, confidence and the evidence for each are in the table of
[craft-update.md](../../docs/ghidra/functions/ps4-omega-eu/craft-update.md#the-other-titles). Static, 84 at most, but the momentum (92).

## Open

What each title has in its own code against what ours flies. The switches exist: `oag_title::craft_laws::UpdateLaws`, all on for Omega.

| Law | Switch | HD | 2048 |
| --- | --- | --- | --- |
| one wall contact a hull point, at its depth along the probe | `hull_touches_nearest` | no (`0x00037438`); ours is right | **has it** (`0x81187fa6`); ours off |
| a touch shared, the nose turned, in 2048's own modes | `shares_hull_contacts` | no | **has it** (`0x811883ae`); factors not read |
| the opening clip that slows | `opening_clip_slows` | **no clip at all** (`0x000ef450`); ours runs Pulse's | **has it** (`0x811d0638`); ours runs Pulse's |
| the stun waits for the slowdown | `stun_waits_for_slowdown` | **has it** (`0x000f1fdc`, `0x000eff9c`); ours off | **has it** (`0x811d019c`, `0x811cd5ba`); ours off |
| the momentum in body axes | `momentum_rides_body` | **has it** (live); ours off | **has it** (live); ours off |
| the vertical damping waits for the air | `vertical_damping_needs_air` | **has it** (`0x000f21d0`); ours off | **has it** (`0x811cd1de`); ours off |
| the airbrake never pushes | `airbrake_never_pushes` | no (`0x000ee730`); ours is right | **has it** (`0x811cf090`); ours off |
| in-air roll levelling, `5` | `air_roll_level` | **has it** (`0x000f1fec`); ours `0` | **has it** (`0x811cd53a`); ours `0` |
| the rolling resistance fades | `rolling_resistance_fades` | **has it** (`0x000f0fc0`); ours off | **has it** (`0x811cd25a`); ours off |

- HD without an opening clip has no switch: ours needs a third choice beside Pulse's and Omega's. Check first what keeps a fast
  craft from passing a wall there, since the clip is what does it on ours.
- `0x81000930` picks 2048's own modes, so a mixed room, which races HD's rules, must stay on HD's column.
- Not looked for: the brakes' level, the order of turn and force, the upright gate of the in-air bias, the floor's
  restitution, the grid's rebound (items 1, 3, 5, 7, 8, 12, 13, 16 of the Omega page).

## Next Steps

1. 2048: switch the laws on one at a time and step the captured frames of
   `docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md` ("One step against the original"); the nearest contact and the clip
   first, they may be why 2048's grind does not match.
2. HD: the same with the RPCS3 captures of `docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`; the vertical damping and the momentum first.
3. A race sweep a title, as `crates/raceplay/tests/pair_law_sweep.rs` does it, before either goes in.
