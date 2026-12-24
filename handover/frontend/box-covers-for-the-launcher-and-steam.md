---
status: ready-to-wire
titles: [all]
updated: 2026-12-24
summary: "Opt-in: download each game's front cover for the launcher's cards and the Steam entry; the source is checked, nothing is built"
size: M (50)
difficulty: easy (60)
---

# Box covers for the launcher and the Steam library

Decided 2026-12-24: front covers in both places, **off until the player turns them on**. A new
feature, so it waits for the release after 0.5.0; a first version is built on the branch
`box-covers`, not merged.

Today both places use the disc's own pictures (`oag_source::art`: `PIC1.PNG`, `ICON0.PNG`), and
those stay the default and the fallback.

## The source, checked 2026-12-24

libretro's thumbnail collection (the repositories under `github.com/libretro-thumbnails`, one a
console) needs no account and no key: one PNG a game under
`Named_Boxarts/<No-Intro or Redump name>.png`. Read through GitHub's raw file address it answered
(Pulse EU: 200, a 512 x 878 PNG of 598 KB). The same path on `thumbnails.libretro.com`, the address
RetroArch is known for, answered 404 in three spellings; the right one was not found. The README
states no licence or terms.

| Title | Cover there |
| --- | --- |
| Pulse (PSP), EU, USA and Asia | yes |
| Pulse (PS2), EU | yes |
| Pure (PSP), EU, USA and Japan | yes |
| 2048 (Vita), USA | yes, small (167 KB); the HD and Fury packs have their own |
| HD, HD Fury (PS3) | none |
| Omega Collection (PS4) | none |

Entries of 40 to 60 bytes are links to another file's name, so a client follows them by name.

Others: SteamGridDB (what EmuDeck's Steam ROM Manager uses) wants a key per player; ScreenScraper
an account per player and a registered program; TheGamesDB probably a key.

## Next Steps

1. A way for HD, Fury and Omega: a cover the player picks as a file. It works for every title, needs
   no network and is worth building first.
2. The download: a setting, off by default, that says which service is asked and that it learns the
   game's name and the player's address. One request a title, kept in the cache folder, never retried
   on each start, no request on a metered or missing network.
3. The launcher's card and `crates/game/src/steam/artwork.rs` (`PORTRAIT`) take the cover when there
   is one. A player's own Steam artwork is never overwritten (`oag-steam` already keeps it).
4. Wording for the setting: two short options to the maintainer first.

No cover may be committed or shipped: they are Sony's.

## Open

- Whether libretro is content with another program reading its server: ask before release.
