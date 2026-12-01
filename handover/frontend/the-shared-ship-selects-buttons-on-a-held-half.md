---
status: blocked-maintainer
titles: [pulse]
difficulty: easy (75)
updated: 2026-12-01
summary: "Shared Ship Select: our cross and back on a held half differ from the original's; wire the original's or keep ours"
size: XS (75)
---

# The shared Ship Select's buttons on a confirmed half

The look is wired: a confirmed half greys its arrows and counter and writes nothing, and the two rows are
kept for the run only, as the original does (`docs/ui/selection-screens.md`, "A confirmed half" and "What a
seat opens on").

## Open

- The original's cross toggles the hold (either pad); pad 1's triangle leaves the page whether or not a half
  is held; pad 2's triangle does nothing. Ours ignores cross on a held half and lets either seat's back
  take its hold back, then leave. Seen on one boot, table under "A confirmed half".

## Next Steps

1. Maintainer's call. To follow the original: `Picker::update` hears cross on a locked picker and
   `Session::confirm_shared` unlocks it; `Session::unlock_shared`'s back path and the partner's back go.
   Update `drive_ground_truth::screens::the_second_seat_of_the_shared_ship_select_pops_back_to_track_select`.
