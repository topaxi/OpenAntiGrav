---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-26
summary: "3DS and PSP campaign: Tournament cells show a lock because the ports cannot run legs; wire the legs and remove it"
---

# Console campaign: Tournament cells show a lock

`RACE CAMPAIGN` runs on both ports (`ports/n3ds/drive/src/campaign.rs`), and every Tournament cell
is drawn locked. The lock is only drawn: nothing about it is saved. Pulse's grids open without one
(the non-tournament cells of each grid hold more than its `RequiredPoints`).

## Open

- The ports cannot chain a Tournament's legs, so its cells cannot be flown or medalled there.

## Next Steps

- Carry `oag_raceplay::tournament::Progress` across races in the ports: the next leg's circuit,
  seed, grid order and `grid_places_people` go into the race as `set_next_leg` sets them on the
  desktop (`crates/game/src/app/session/tournament.rs`).
- Move `tournament_results` out of `crates/game/src/app/race_stage/endrace.rs` into
  `oag-raceplay` (`endrace-pages`), and pass the last leg's rank into
  `campaign::filing`, which records `None` today.
- Offer `Next Race` between legs (`menu_options` already takes it), then drop the Tournament
  lock in `campaign.rs::open_cells` and the refusal in `menu.rs::cell_choice`.
