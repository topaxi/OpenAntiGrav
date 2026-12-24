---
status: parked
titles: [all]
updated: 2026-12-25
summary: "Network races never pause; a budgeted lobby pause or a LAN host pause is undesigned; resume art is text"
---

# Pause in multiplayer: what is left

Local split screen pauses per seat with a `3 2 1 GO` resume countdown
([split-screen.md](../../docs/rendering/split-screen.md), "Who plays which slot"; decided
2026-10-14, chosen). Network races do not pause on Start or focus loss
([networking](../../docs/networking/README.md)).

## Open

- **No way to pause a network race.** Options if wanted: a budgeted lobby pause for private races
  (count, length, hard timeout; needs a server message and lobby settings), or for a trusted LAN
  client host the local rule plus the timeout. Either must be an event in the input stream,
  stamped with its tick, so every peer freezes and resumes together and the replay records it
  (see the `seat-changes-as-input` lane).
- The resume countdown on the four titles with no art is text in the `HUD` face
  (`HudArt::resume_countdown`); HD's `321go` billboards or 2048's `321Go_2048.vex` would be new art
  placement. A paused race draws no resume row, so a click anywhere resumes.

## Next Steps

Nothing queued. Revisit if players ask to pause online.
