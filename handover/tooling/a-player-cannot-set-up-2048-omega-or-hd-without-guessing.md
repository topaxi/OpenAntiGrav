---
status: blocked-maintainer
titles: [2048, omega, hd]
updated: 2026-12-25
summary: "Setup guide unwalked on real Windows and macOS; a Vita .pkg is not readable and its unpack command is undecided"
---

# A player cannot set up 2048, Omega or HD without guessing

The player's guide is [installing.md](../../docs/overview/installing.md).

## Open

- **A Vita `.pkg` is not readable** (the PFS key is console-derived,
  [vita-package.md](../../docs/formats/vita-package.md)). The guide names `.vpk` as the way in; no
  real NoNpDrm `.vpk` has been tried, only stand-ins. Whether to offer an unpack command at all is
  undecided, since it needs a licence key from the player's own copy.
- **Not walked:** a real Windows PC (only Wine), macOS, a clean machine with no system libraries,
  the unpack chains, Pulse DLC mounting (the dry run prints no pack line) and audio.
- 2048's patch: `data1` against `data2` and the DLC packs' order against it are chosen, not
  measured ([patches.md](../../docs/formats/patches.md)).

## Next Steps

1. Decide on the `.pkg` unpack command.
2. Walk the guide on a real Windows PC and a Mac.
