# ADR-0110: The fire law follows the driver

## Status

Accepted (2026-12-08, maintainer).

## Context

Two laws decide when an opponent fires a forward weapon (`oag_raceplay::FireLaw`):
`Original`, the original's `WeaponAi_DecideFireOrAbsorb` ported as `oag_ai::weapon_ai`
and rolled on the title's `WeaponAIstats.xml` odds, and `Ours`, this project's
own gates in `oag_ai::Driver` ([ai.md](../../gameplay/ai.md#shooting-at-somebody)).
Two drivers steer the opponents: the recovered original driver
(`RaceSim::use_original_ai`, the default for every race with opponents) and this
project's (`oag-game --ai ours`, or the fallbacks `oag_game::ai_choice` and
`use_original_ai` name) ([ai.md](../../gameplay/ai.md#which-ai-flies-2026-10-13)).

Until now the law was chosen per race by whether the title's `WeaponAIstats.xml`
read, independent of the driver: every disc title ships the file, so this
project's driver fired on the original's law everywhere, and `FireLaw::Ours`,
tuned since to use every weapon at least as well as `Original`
([ai.md](../../gameplay/ai.md#our-fire-law-uses-what-it-holds)), ran only in the
sweeps and on races without the file.

The maintainer decided on 2026-12-08: "original ai shall always use original fire
law, but our AI may/should use our fire law".

## Decision

1. Opponents the original driver flies fire on `FireLaw::Original`, on every
   title, disc or not.
2. Opponents this project's driver flies fire on `FireLaw::Ours`, on every title,
   whatever made it fly: `--ai ours`, several humans, a 2048 event with no `ai`
   block, or `use_original_ai`'s own fallback (no AI tables, no closed lap).
3. **The original driver on a race whose `WeaponAIstats.xml` did not read fires on
   `FireLaw::Ours`.** `Original` rolls the per-weapon `useAgainst*` and `absorb`
   odds, which are the disc's authored data. Lineage inheritance
   ([weapon-lineage.md](../../gameplay/weapon-lineage.md)) already covers the
   decision *terms* (`oag_title::weapons::OpponentFire`), not the odds: inheriting
   them would mean reading another title's file, which a race whose own file failed
   cannot count on, or transcribing it into a `const`, which CLAUDE.md forbids.
   `Original` without odds holds every weapon to the flag (`fire_situation` has no
   row to roll), the field that never fires which 2026-10-19 fixed once already.
   The loader report already says, per race, that the file did not read and that
   opponents fire on this build's own rule. Every disc title names and ships the
   file, so this case is a broken read or a setup with no title (a headless
   fixture, a custom track), not a title's normal race.
4. `RaceSim::set_fire_law` stays, as an override of both rules for a sweep; it
   still cannot give `Original` a race with no odds.
5. The rule is derived, not stored: `RaceSim::fire_law` reads whether the original
   driver flies at the moment it is asked, so a replay rebuild, a fallback or a
   late `use_original_ai` needs no second switch.

## Consequences

- `--ai ours` races, network races with several humans and 2048 Elimination events
  now fire on our law where they fired on the original's. Their opponents fire
  differently from before; a replay recorded under those conditions before this
  change rebuilds under the new law (nothing is released, so no format bump).
- A default race (original driver, odds read) does not change.
- Tests and tools that load a disc race and never call `use_original_ai` now fly
  this project's driver on this project's law; one that means to measure
  `Original` there must call `use_original_ai` or `set_fire_law`.
- The original driver's fallback in decision 3 is this project's law under the
  original's steering: a mixed field, said in the loader report, rather than one
  that never fires. If the maintainer prefers the original driver to hold fire in
  that case, decision 3 is the one line to change (`law_of` in
  `crates/raceplay/src/field/fire_law.rs`).
