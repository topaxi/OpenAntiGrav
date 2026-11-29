---
status: parked
titles: [all]
updated: 2026-11-29
summary: "ADR-0104 decision 6's removal of the LAN screen from under another screen has no live caller"
kind: debt
categories: [frontend]
---

# The LAN screen's removal from under another screen has no live caller

`docs/architecture/navigation-map.md`, "Nothing pushes a screen over the LAN screen", has the
evidence: [ADR-0104](../../docs/architecture/adr/0104-menu-screens-are-entries-on-the-activity-stack.md)
decision 6 describes JOIN GAME's Ship Select sitting over the LAN screen, and no flow puts it,
or anything else, there.

## Open

- `Session::close_lan_screen` removes the screen through `ActivityStack::pop_from_under`, whose
  "those over it stay" half no flow reaches, so no drive test can cover it.
- The unit test guards `pop_from_under`, not `close_lan_screen`'s use of it.

## Next Steps

1. If a flow comes to push a screen over the LAN one, give it an in-and-out drive test.
2. Else, at the next change to the screen stack, decide whether to drop the removal from under
   for a plain pop. No ADR was written for the discrepancy (lead's call, 2026-11-29).
