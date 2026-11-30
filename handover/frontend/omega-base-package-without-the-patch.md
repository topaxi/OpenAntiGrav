---
status: measure
titles: [omega]
updated: 2026-11-30
summary: "Omega base alone runs; open: which EnvSettings is right, the sound cue census, a web trap and two failures seen with the patch too"
size: M (30)
difficulty: medium (30)
---

# Omega from the base package alone, without the patch

2026-11-30, lane `omega-base-only`: a base-only `.pkg` or `omega-eu` folder boots to the
menus and races, on desktop and in headless Chromium, and the load report names what it
lacks. The evidence, the base-against-patch table and the identification rules are in
[omega-status.md](../../docs/formats/omega-status.md#the-base-package-alone-2026-11-30-omega-base-only).

## Open

- **Which `.EnvSettings` is right.** The base copy carries the HDR and Bloom block and the
  patch's `data08` copy does not, so a base-only race on `tech_de_ra` draws the bloom chain
  and the road reads near white, where the patched race does not. Neither has been compared
  with the original.
- **Sound cues.** The patch replaces `frontend.bnk`, `Music.bnk`, `Ship_NGP.bnk`,
  `Speech_NGP.bnk`, `Weapons_NGP.bnk` and adds 20 `.wem` streams. Seen in one race report:
  base `Weapons_NGP.bnk` cues switch by state on nothing. Which other cues differ, and what
  reads the 20 `.wem`, is not censused.
- **The base's menu backdrop is clipped at far 100** (its skin authors no `farZ`). Read as
  what the base build itself would draw, confidence 75, not watched on a PS4.
- **Turkish** is offered on a base-only source, though the base executable's language table
  has no row for it.
- **Not specific to the base, seen on both**: `--race --mode zone --track
  'Data\Environments\Zone_3\track.vex'` decodes to no triangles; `--race --team VanUber`
  finds no `handlingstats.xml` (the menu path to that team was not tried); in the browser the
  2048 campaign's first event (`environments2048\tower`) ends in a wasm `unreachable` trap on
  the load worker (a web build of `5f1b13044` traps too), while it loads on desktop.
- **Not tried**: three patch-only font families have no named reader; the base's 15,618
  shader files that differ in size from the patch's are not compared beyond the races drawing.

## Next Steps

1. Capture one Omega race on each `.EnvSettings` copy and compare the bloom block (shadPS4
   with the patch removed, if it boots; its race shots are untrusted for pairs).
2. Get the panic text of the browser trap on `environments2048\tower` (a `--dev` web build
   names the frames), then say whether it is memory.
3. Census the sound banks out of the `.psarc` archives and name the cues that differ.
