---
status: measure
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-09
summary: "Our driver leads Rocket and Cannon shots: accuracy up past noise (modest, capped by a 3 s patience), hit totals flat; Plasma lever still open"
size: M (40)
difficulty: medium (45)
---

# Our AI's aim lean rarely engages

Lane `ai-aim-steer` built `oag_ai`'s `driver/aim.rs`: our driver holding a Rocket, Plasma
(or charging a bolt) or Cannon leans toward the rival `Driver::aimable` accepts, on a
straight with 250 units of straight road past it. Measured in `docs/gameplay/ai.md`,
"Lining up a shot": Pulse Cannon rounds and hits rise, hits per shot do not move for any
of the three, lap and rescues sit inside the noise band.

Lane `ai-aim-steer`'s follow-up added the lead (`oag_ai::Rival::drift`, `oag_ai::Shot`,
`led_miss`, `Driver::leads`, `LEAD_PATIENCE`): the lean aims where the rival will be, and
a Rocket's and a Cannon's trigger wait up to 3 s for a predicted miss under 4 units.
Measured in the same section, "Leading the target": hits per shot Pulse Rocket 0.53 to
0.59, Cannon 0.80 to 0.84 (Pulse) and 0.85 to 0.89 (HD); HD Rocket unchanged; lap, walls,
rescues, shield inside the noise band.

## Open

- **Patience against accuracy.** Waiting for a lead without limit gave Rocket 0.75 and
  Cannon 0.93 on Pulse, but held Rockets to the end of the race and blocked later
  pickups; 3 s keeps the pickups and part of the gain. Total hits do not rise either way.
- **The Plasma does not gain.** Its press is not gated (gating it left most bolts unused);
  leaning through the 1 s charge does not line the release up: 0.42 hits per bolt off and
  on with Plasmas handed out.

## Next Steps

1. Patience per weapon: sweep `LEAD_PATIENCE` (1, 3, 6 s) and `LEAD_MISS` per weapon
   against the nudged arm, watching unused and total hits as well as hits per shot.
2. Plasma: read the rival's drift over the charge (`OAG_SWEEP_DIAG=1`, `SHOT` lines) to
   see whether any prediction over ~2 s beats none; if not, leave the Plasma's lean at
   zero once step 3 makes it per weapon.
3. Once the lever lands: make the lean tunable per unguided weapon (Rocket, Plasma,
   Cannon each with its own strength in `oag_ai::Tuning`, on by default, no global off
   switch; maintainer 2026-12-09), so a weapon whose sweep shows no gain can be set
   to zero without touching the others. Per weapon: `PULL` (strength, 0 is off),
   `MIN_RANGE`, a range ceiling (today the shared `weapon_range`, 200), a lead time
   (if the lever is a lead: where the rival will be at impact), and the timing: when
   to start leaning before release and how long to hold it. The timing matters most
   for the Plasma, whose bolt charges before it leaves: the lean has to start early
   enough and hold through the charge, and a lead has to cover charge time plus
   flight time. The charge time and projectile speed come from the disc's weapon
   tables, never retyped as tuning; only the lean's own start/hold is a tuning value.
   Stay shared: `RECOVERY`, `MARGIN` (track safety) and `awareness_range` (what the
   pilot sees, the main limiter today).
4. Expose the per-weapon lean values to mods (maintainer 2026-12-09, "might also be
   interesting for the modding api"). Nearest existing surface: `oag-mod.toml`'s
   `[weapon-stats.<mode>.<weapon>]` tables (`crates/mod/src`); a sibling table for our
   driver's lean per weapon fits it. They change the simulation, so they belong in
   what a race hashes and what a joiner mounts (ADR-0103), and the change updates
   `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md` in the same commit
   (CLAUDE.md, "A mod API change updates the mod author skill").
5. Scale the lean and the lead by `oag_ai::Difficulty` (maintainer 2026-12-09), the way
   `difficulty.rs` degrades a competent driver: Ace keeps today's law unchanged; lower
   levels take a share of the rival's drift for the lead ("lead skill", little or none at
   Novice) and a weaker `PULL`, optionally a small aim error. With step 3 the values
   become per weapon x per level.
