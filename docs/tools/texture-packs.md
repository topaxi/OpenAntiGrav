# Texture packs

**Status: the engine draws a pack that is turned on on the MODS page.** Fan
texture packs for PPSSPP and PCSX2 replace Wipeout Pulse's and Pure's textures with larger
ones. A player adds a pack's `.zip` with the launcher's ADD GAME, DLC OR MOD
([launcher.md](../ui/launcher.md), "Texture packs"). reTokyo's Pure pack is
mostly a menu pack: of its 110 keys that hit a `pure-psp-eu` texture and name a PNG it holds
(the census gives the same figures on the USA disc), 91 are menu, intro and font pictures
and 19 are race pictures (3 HUD parts, 1 banner, 3 Vineta K textures and 12 of Pro Tozo,
which is not on the disc), so a race changes little (on Vineta K the Feisar banner and the
HUD bar edges, a few hundred pixels of a 960x544 frame). Pure's menus draw its pictures; the
fonts stay the disc's ([ppsspp-texture-pack.md](../formats/ppsspp-texture-pack.md#wired),
"Pure's menu pictures").
This page is how to get the packs, where they live, and how they travel to a
device. What a pack is and how its keys are computed:
[ppsspp-texture-pack.md](../formats/ppsspp-texture-pack.md).

| Pack | Repository | Needs |
| --- | --- | --- |
| Pulse | `reTokyo/WipEout-Pulse-Upscale-Version` (about 910 MB) | Pulse EU or USA |
| Pure | `reTokyo/WipEout-Pure-HD-Texture-Pack` (about 9 MB, user interface only) | Pure EU, USA, Japan or a demo |
| Pure + Pulse 2026 | one `textures.zip` (553 MB) in NR74W's `WipEout Mods` download; **not fetched by the script** | either game, PSP |
| Pulse PCSX2 2026 | one 668 MB zip in the same download; **not fetched by the script** | Pulse EU, PS2 ([pcsx2-texture-pack.md](../formats/pcsx2-texture-pack.md)) |

**The whole `WipEout Mods` download is a pack folder too.** Put the zip (or the folder it
extracts to) in `data/texture-packs/` as it is: each pack it holds for a title this engine
plays is offered on the MODS page, read where it lies inside the zip with nothing extracted
([mods.md](mods.md), "Pack collections"). Its DuckStation, N64 and RetroArch packs are left out.

The two repositories are early 2020 snapshots; the 2026 `textures.zip` is the maintained
pack and reuses their keys. Put it in
`data/texture-packs/WipEout-Pure-Pulse-PPSSPP-Pack-2026-07-25/textures.zip` by hand
(or point `OAG_TEXTURE_PACK_ZIP` at it); `just push-data` carries any folder there that holds a
`textures.ini`, a `textures.zip` or a `pack.zip` (a PCSX2 pack), and any loose `.zip` there (the whole
"WipEout Mods" download).

**Both repositories are unlicensed fan derivatives of the games' textures.** They
are never committed here: they live under the gitignored `data/` and `just
audit-leakage` stays green with them present.

## Fetch

```sh
just fetch-texture-packs                  # both, at the commit scripts/texture-packs.pin names
just fetch-texture-packs WipEout-Pure-HD-Texture-Pack   # one
just fetch-texture-packs --update         # move the pin to each repository's head, then commit the pin
```

A shallow clone of one commit into `data/texture-packs/<name>/`, detached at the
pin. A checkout with local edits stops the script instead of being replaced; it
deletes nothing. `OAG_TEXTURE_PACKS=<dir>` puts the checkouts elsewhere.
`scripts/texture-packs.pin` is one `name url commit` row per pack and is the only
tracked file about them.

Each checkout also gets an `oag-mod.toml`: the manifest the game would otherwise recognise from
the folder (id `ppsspp.<name>`, `default-enabled = false`, `[texture-pack] format = "ppsspp"`, the
pin's URL as `repository` and its owner as author, and `titles` from the `[games]` serials,
`["wipeout-pure"]` for the Pure pack), written by `oag-mod init-pack`. It is listed in
the checkout's `.git/info/exclude`, so it never makes the tree dirty, and a re-run never rewrites
one that is there: edit it freely (a licence, a name). `just push-data` carries it with the rest
of the folder. [mods.md](mods.md), "Texture packs", has the details.

A pack is the PSP's alone: on a Pulse PS2 source (same title, other platform) it is not listed on
the MODS page and a race or the front end does not open it ([mods.md](mods.md), "Texture packs").

In a git worktree, `just link-data` links the main checkout's `data/texture-packs`.

## Where a pack is looked for

A pack folder is PPSSPP's own layout (`textures.ini` and the PNGs it names, or a
`textures.zip`), so the same folder works in two places:

1. `data/texture-packs/<name>/` here, and on a device
   `<XDG_DATA_HOME>/oag/texture-packs/<name>/` (see below).
2. A PPSSPP install: `<memory stick>/PSP/TEXTURES/<game serial>/`, which is
   `~/.config/ppsspp/PSP/TEXTURES/<serial>/` on Linux. A player's existing PPSSPP
   texture folder is the second search location, so a pack installed for PPSSPP
   needs no second copy.

```sh
just fetch-texture-packs --install-ppsspp ~/.config/ppsspp          # symlinks, one per serial in [games]
just fetch-texture-packs --install-ppsspp ~/.config/ppsspp --copy   # copies instead (without .git)
```

The script refuses to replace a folder that is not its own symlink.

Both locations are on the mod search path: a pack found there is a mod that starts off, switched
on on the MODS page and drawn in a Pulse race (see [mods.md](mods.md), "Texture packs", and "Wired"
in [ppsspp-texture-pack.md](../formats/ppsspp-texture-pack.md#wired)).

## Deploy to a Steam Deck or an Android phone

```sh
just push-data deck                       # the picker lists texture-packs/<name> rows
just push-data android 'texture-packs/*'  # or by glob
```

Each pack is one picker row, marked "on device", "partial" or "-" like a disc
image, and lands in `<XDG_DATA_HOME>/oag/texture-packs/<name>/` (the app's
`files/data/oag/texture-packs/` on Android). Only files that are missing or differ
in size are copied; `.git` is left behind. The Pulse pack is 1,941 files, so the
first copy is slow.

## Checking a pack against a disc

```sh
just test-data    # crates/texture/tests/ppsspp_pack_ground_truth.rs
```

It skips when a pack is absent or not at the pinned commit. The result per pack and
directory is in [ppsspp-texture-pack.md](../formats/ppsspp-texture-pack.md#what-was-loaded-the-census).
