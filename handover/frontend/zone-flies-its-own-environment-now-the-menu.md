---
status: measure
titles: [all]
updated: 2026-09-16
summary: "Whether HD's Zone circuit list holds 28 circuits or 4 is unverified; the List builder and zone_ selector are unread"
categories: [frontend, rendering]
difficulty: hard (35)
---

# Zone's circuit list: what the original offers is unverified

The Zone environments are loaded and the CIRCUIT row is filtered by mode (`oag_title::ZoneCircuit::menu_tracks`);
HD also offers the ordinary circuits (`also_race_circuits: true`, built on play recollection). Evidence:
[hd-frontend.md](../../docs/formats/hd-frontend.md#zone-is-a-mode-list-entry-not-a-separate-screen---and-the-walk-that-would-settle-whether-it-widens-is-blocked-on-hardware-access),
[track-selection-screen.md](../../docs/ghidra/functions/ps3-hdfury-eu/track-selection-screen.md).

## Open

- Whether HD's `Track Creation` list under `Mode=Zone` holds all 28 circuits or only the four Zone ones. The
  maintainer's recollection (2026-09-03) is "the full track list, with a few zone-only ones mixed in"; no capture or
  decompile confirms it.
- The code that populates the shared `Track` list is not in `TrackSelection_Screen`; the generic `List` widget
  framework is unread (it could filter by mode).
- The executable's selector that puts `zone_` into the `%s\%strack%s.vex` template is unread, which caps the findings
  here at confidence 94.

## Next Steps

1. `scripts/rpcs3-drive.py browse --nav "Main Menu=right" --nav "Single Player=down,down,down,down,cross" --screen
   "Track Creation" --button right --steps 28` selects `Zone` and walks the carousel: 4 rows or 28 settles it.
2. Else find the `List` widget framework's item-count and data-binding code (from the vtable slots at
   `PTR_PTR_008b1ecc`, or the data-source attribute of `racebox_definition.xml`'s `<List>`).
