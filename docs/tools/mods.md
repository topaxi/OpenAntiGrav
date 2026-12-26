# Mods

A mod adds content to the game without touching the program. The menu is the first
thing a mod can reach: a mod attaches rows to a title's main menu. Tracks, craft and
pilots have folders reserved (`tracks/`, `craft/`, `pilots/`) and nothing reads them
yet. The decision is [ADR-0066](../architecture/adr/0066-the-menu-is-the-disc-plus-mods.md);
the menu side is [menus](../architecture/menus.md#the-main-menu-is-the-discs-plus-mods).

## A mod is a folder, a zip or a `.oagmod`

| Form | What it is |
| --- | --- |
| a folder | a directory with `oag-mod.toml` at its root |
| `.zip` | the same files in a zip, made by any zip tool |
| `.oagmod` | a zip under this project's extension; the same reader, no difference |

It is **read in place**: a folder file by file, a zip entry by entry, nothing is
unpacked to disk. A zip of the folder itself (`my-mod/oag-mod.toml`, rather than its
contents) is read with the wrapping directory stripped. A path that leaves the mod
(`..`, an absolute path) is refused.

Searched, in this order: `$OAG_MODS` alone when set (a path list), else `data/mods/` (a
checkout), `assets/mods/official/` (the official mods, the [`official-mods`](https://github.com/OpenAntiGrav/official-mods)
submodule, `oag_mod::OFFICIAL`), `assets/mods/examples/` (the example mods, the [`mod-examples`](https://github.com/OpenAntiGrav/mod-examples) submodule;
both found when the game runs from a checkout), `mods/` beside the program (or the AppImage), and `<data dir>/oag/mods/`
(`~/.local/share/oag/mods/` on Linux), then the texture packs: `data/texture-packs/`,
`<data dir>/oag/texture-packs/` and a PPSSPP memstick's `PSP/TEXTURES/` (under `~/.config/ppsspp` on
Linux). Each directory is searched one level deep: a folder holding `oag-mod.toml`, or a
`*.zip`, or a `*.oagmod`, or (a texture pack, below) a folder holding `textures.ini` or `textures.zip`.
A path found twice (a memstick folder linked once per game serial) is one candidate.
`just mods-list` shows what the search finds and what it left out.

**Adding a mod from the chooser.** ADD GAME, DLC OR MOD (the launcher's button, [launcher](../ui/launcher.md),
"Adding a game") takes a mod `.zip` or `.oagmod` (or a texture-pack `.zip`) by its contents, not its
name, shows its manifest name and says it is a mod (and that it runs code, when its manifest has an
`[extension]`), then puts it in `<data dir>/oag/mods` (the first folder of `$OAG_MODS` when that is
set), mounts its fallback entries at once, and leaves it in the state a mod put in that folder by hand
has (`default_enabled`, the player's switches); the flow changes no permission or default. A mod
**folder** is not taken: zip it first. The search above skips a folder whose name starts with a dot
(`.oag-adding`, where the add stages its files), so a half-copied mod is never listed. The mods
folder may be on another drive than the games folder (`$OAG_MODS`, a setting): a file on a desktop
is staged in the mods folder's own `.oag-adding` and renamed from there, so it is whole before it has
its name; on a phone a mod inside a picked `.zip` is named and confirmed before it is placed
([Android](android.md), "Adding a game").

## The manifest

`oag-mod.toml`, checked against [`schemas/v1/mod.tosd`](../../schemas/v1/mod.tosd):

```toml
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "topaxi.example"        # unique, stable: lowercase letters, digits, '.', '-', '_'
name = "Example"
version = "1.0.0"            # the mod's own semver release
authors = ["A. Modder"]
license = "CC-BY-4.0"        # an SPDX expression ("MIT OR Apache-2.0"), or:
# license-file = "LICENSE"   # a file in the mod (not both)
description = "What it adds."
repository = "https://example.org/example"   # optional
# homepage, keywords = [...], titles = ["wipeout-pulse"], needs-titles = ["wipeout-hd"], needs-title-count = 2, oag = ">=0.1", default-enabled = false, network-races = false (optional)
```

The tables beside `[mod]` are the sections below (`[weapon-stats]`, "Weapon tuning";
`[ai-aim]`, "AI aim"; `[tournament]`, "Tournament grid").

A mod **with no licence loads**, and the mods list and the load report print `no license
stated`. `oag` is a semver requirement against this build; a mod asking for another
version is left out and named. `titles` names the titles the mod is for, by
`oag_title::Title::slug` (`wipeout-pulse`, `wipeout-hd`, `wipeout-omega-collection`);
a mod whose `titles` leave out the running title is neither loaded nor offered on it: its
menu rows, strings, MODS page entry, campaigns and (for a texture pack) the pack a load
considers are all left out, and a `debug` line names the skip (empty `titles`: any title).
`just mods-check <path>` opens a mod and checks its manifest. `needs-titles` names titles whose
disc the mod draws from: the mod loads without one, and its MODS entry says `NEEDS  WIPEOUT HD DISC`
while none is on the search path. `needs-title-count` (2 or more) says how many titles' discs
the mod needs to be of any use, without naming them (RACE REMIX: 2, a track from one and a
craft from another). A build that can only ever read one disc (the web page,
[web.md](web.md#official-mods)) does not offer a mod that needs another title's disc or more
than one title; on a desktop `needs-title-count` changes nothing, since discs can be added.

## Campaign medals: `[campaign-medals]`

A mod may replace the colour swatch Pulse's **Cell Selection** fills a medal hexagon with by
frames of a medal atlas (Grid Selection's tier hexagons keep the swatch):

```toml
[campaign-medals]
source = { title = "wipeout-hd" }   # or { mod = "<key of [icons]>" }
per-difficulty = true               # one block of three tiers per difficulty
# tiers = ["gold", "silver", "bronze"]   # a { mod } atlas: the tier of each row, top to bottom
```

- **`source`**: exactly one key. `title` is a title slug whose own disc ships the atlas. Only
  `wipeout-hd` is read today (`Data\FE\Images\Hexmedal_HD.gtf`, DATA04's three-block copy); the
  mod runs wherever its `titles` allow and shows the swatches when that disc is not on the search
  path (the load log says why, and `needs-titles = ["wipeout-hd"]` puts a NEEDS line on the MODS
  page). The frames are read off the player's disc at run time; the mod ships none of them. `mod`
  names a key of `[icons]`: the mod's own atlas, a PNG (an SVG atlas is refused by name and the
  swatches stay), cut into equal rows (below).
- **`per-difficulty`**: a cell draws the block of the difficulty its best medal was earned on
  (`best_difficulty`: easy, medium, hard from the top, 183 px apart); a medal with no saved
  difficulty draws the middle block (`CellSelection::medal_block_at`, the rule HD's Cell Selection
  shares; chosen, not measured). Grid Selection's tier hexagons keep the title's colour swatch:
  HD's Grid Selection has no tier medal hexagons. Without it, the first block. Pulse's Cell
  Selection target rows also keep the colour swatch in each tier's colour (the atlas fills the
  hexagons only); on an HD-dialect title the target rows carry the medal widget, one per listed tier.
- **`tiers`**: names the tier of each atlas row, top to bottom, by the names a campaign's tiers
  carry (`gold`, `silver`, `bronze`, or a `[[medal-tier]]` of a campaign's own,
  [custom-campaign.md](../formats/custom-campaign.md)), each once; absent, gold, silver, bronze. A
  tier no row names draws its declared colour as a swatch. A `title` source uses the title's own
  row order (`oag_title::Campaign::medal_rows`, gold, silver, bronze) and ignores it, so a campaign
  tier other than those three draws its colour there.
- **A `mod` atlas's layout**: one column of equal frames, no gaps. The image is `tiers` rows tall
  (3 when absent) in each block, and three blocks (easy, medium, hard from the top) when
  `per-difficulty`, so a frame is the image's width by its height divided by `rows x blocks`; any
  resolution works, and an image that does not divide into whole rows is refused by name. The
  frame is drawn scaled to the hexagon (Pulse's hexagons are flat-topped; the example's frames
  are drawn to fit). A title's atlas is the one fixed layout above (60 px frames, 61 px pitch).
- **Whose campaigns**: a mod that carries campaigns of its own (`campaigns/*.toml`) has its
  `[campaign-medals]` drawn on those campaigns' screens only; the disc's own campaign and other
  mods' campaigns keep the title's swatches. A mod with no campaigns (`official/hd-medals`) is
  title-wide. A campaign's own mod wins over a title-wide one whatever order they load in, and a
  campaign mod's art never repaints the disc's own campaign.
- **Placement**: a 60 px atlas frame is drawn scaled to the hexagon's own rect (Pulse's
  `Outline_x_y`, 32 x 32 layout units), untinted, the same rect the swatch fills. Frames are 60 px
  tall at a 61 px row pitch.

The schema stays `v1` (ADR-0064: a compatible addition goes into the same major; the header
`version` is the TOML Schema language version, not ours).

## Texture packs

A PPSSPP or PCSX2 texture pack is a mod that starts **off**
([`ppsspp-texture-pack.md`](../formats/ppsspp-texture-pack.md) and
[`pcsx2-texture-pack.md`](../formats/pcsx2-texture-pack.md) have the keys and the evidence). It
needs no `oag-mod.toml`: a folder or a zip with a `textures.ini` at its root (PPSSPP), or a
`textures/<serial>/replacements/` folder (PCSX2), or a folder holding a `textures.zip`, is
**recognised** and given a manifest: `id`
`ppsspp.<name, lower-cased and slugged>` (`pcsx2.<name>` for PCSX2) (a bare `textures.zip` takes its folder's name), `name`
that name, version `0.0.0`, no authors, no licence (`no license stated` on the MODS page),
the pack's `[games]` serials, and `titles` from them (below). A pack's author who wants a name, release
and licence writes an `oag-mod.toml`, which wins, and so does the one `just fetch-texture-packs` writes
into each checkout it makes (below):

```toml
[mod]
id = "someone.pulse-hd"
# ... the usual keys ...
default-enabled = false      # optional; absent means false for a mod with [texture-pack], true otherwise

[texture-pack]
format = "ppsspp"            # or "pcsx2"; anything else refuses the mod by name
# ini = "textures.ini"       # PPSSPP: where the ini is in the mod (default)
# folder = "textures/SCES-54748/replacements"   # PCSX2: required, where the PNGs are
# serials = ["UCES00465"]    # absent: read from the ini's [games], or the PCSX2 folder's name
```

- **Titles.** A pack's `[games]` serials name the title it is for: the game resolves each serial
  (`UCES00465` or `UCES-00465`) through the titles' own tables (`oag_source::title::by_serial`: a
  serial a title lists for its releases, or one a sibling's deny-list names as that title's) and
  gives a pack whose manifest names no `titles` the slugs of the titles that resolved, each
  once. A Pure pack is a `wipeout-pure` mod, so it is not loaded, offered or reported on a
  Pulse race (the old `texture pack not used: ... its [games] does not name UCES-00465` warning
  was that pack being tried and refused). A serial no title lists adds nothing, and a pack none
  of whose serials resolve is for every title. An author's own `titles` win. A pack for the
  right title but another pressing (an EU pack on a US disc) still reaches the load and still
  warns, since the serial check there is the PSP's.
- **One platform each.** A PPSSPP pack's keys are the PSP's guest memory and a PCSX2 pack's the
  PS2's GS memory, so a pack is offered and opened on a source of its emulator's platform alone,
  whatever its `titles` say (`oag_game::mods::is_for_platform`, `oag_raceplay::race_mods::mounting::pack_platform`). Pulse PS2 is
  the same title as Pulse PSP, so `titles` cannot tell them apart; the source's platform
  (`oag_ui::menu::For::platform`, `Finder`'s second argument) does. On any other source the pack
  is not on the MODS page, not in the menu tree or the strings, and not opened by the race load
  or the front end's boot; a `debug` line names the skip, not a `warn`. The platform rule covers
  every pack, including one with no resolvable serial.
- **Pack collections.** A download that holds several packs is offered as each of them: a folder
  with a `Texture Packs` folder in it (or that is one), or a `.zip` that holds packs and is not
  one itself, such as NR74W's `WipEout Mods` download. Inside it a pack is a `textures.zip`, a
  `.zip` under a `Texture Packs` folder, or a folder with a `textures.ini` or a
  `textures/<serial>/replacements/`; only one this build reads is offered (DuckStation, N64 and
  RetroArch packs are left out, and a pack for a game of ours that is not Pulse or Pure is listed
  but never opened, as its serial names no disc we read). A pack inside a zip is read **where it lies**: a zip stored
  uncompressed in the outer one is read through a window over the outer file, so the 4 GB
  download is not extracted (`<zip>!/<path inside>` is the mod's label and what the load reopens;
  a nested zip that was compressed is read into memory). Leave the zip in `data/texture-packs/`
  as downloaded, or extract it there; both are found. The launcher's ADD GAME, DLC OR MOD takes the
  same download as it is ([launcher.md](../ui/launcher.md), "Texture packs").
- **Generated manifest.** `just fetch-texture-packs` runs `oag-mod init-pack` on each checkout,
  which writes the manifest `oag_mod::texture_pack::recognise` would have made (same id, name,
  version `0.0.0`, no licence, `default-enabled = false`, its `format`) from the same
  function, so the two cannot drift, plus the `titles` the serials resolve to (the caller hands
  `oag-mod` the serial-to-title answer, as it knows no title); the pin's URL becomes `repository` and its owner the author
  (the schema wants one; `unknown` when the URL names none). It names **no `serials`**, so they
  keep following the ini when the pin moves; its `titles` is written once, so a pack that gains
  a serial of another title later needs the file regenerated or edited. **An `oag-mod.toml` that is already there is never
  rewritten**, edited or not, which is safe because nothing in the file goes stale (id and name
  follow the folder name). The file is added to the checkout's `.git/info/exclude`, so the script's
  clean-tree check and `--update` still pass. A pack in a PPSSPP install's `PSP/TEXTURES/<serial>/`
  that the script did not fetch is still recognised without one (`--install-ppsspp --copy` copies
  the manifest along with the rest). `oag-mod init-pack <folder>... [--repository URL]` is the
  command; a folder with only a `textures.zip` is refused, since a folder manifest would shadow
  the zip PPSSPP prefers.
- **`default-enabled`** is the one mod key that changes the settings file: a mod that starts
  off is switched on through `[mods] enabled = ["ppsspp.my-pack"]`, beside `disabled` for a mod
  that starts on; an id is in at most one. The MODS list and a mod's ENABLED row write the right one.
  The page's ADDS line for a pack that is on reads **TEXTURES**.
- **What it does.** A race load opens the packs that are on and made for the running title, keeps
  the ones whose `[games]` names the disc's serial (a PSP disc for PPSSPP packs, a PS2 disc for
  PCSX2 ones; the two are never mixed), and the decoders ask them as they build a picture. **Several
  packs stack**: they are asked in [load order](#mod-order), which without a choice of the player's is newest
  first (the `YYYY-MM-DD` in a pack's name, the undated last, equal dates in the order found;
  `oag_mod::texture_pack::release_date`), the first with a picture
  for a texture wins, and a pack that has none (no key, a blank line, or a PNG it does not ship or
  that does not decode) leaves it to the next (`oag_texture::replacer::Stack`). The front end keeps its pack on from boot, or from the MODS switch, until
  it is switched off, so the menus' 3D models (the Ship Select craft included) and the PS2 loading
  screen's wave draw it too; a race
  load uses its own and puts the menus' back, and a load without mods (a benchmark) draws the disc's
  and then restores. On Pure the front end's faces stay the disc's (their palette is
  rewritten at run time) while its menu pictures draw the pack; Pure's menus draw no textured
  model (its Team Selection craft is a still). A PCSX2 pack on a Pulse PS2 race replaces the model textures (ships, tracks)
  by the name PCSX2 gives them; a PPSSPP pack: a `.vex` texture (hulls, tracks) by its key, and the whole-image `.mip`
  textures the load reads for flares, clouds and mist, the race HUD's sprite sheet and the HUD
  the fonts it draws with, each at the picture's own size (a pack picture is a PNG or a PPSSPP `.zim`);
  the PNG is read the first time its
  texture is decoded, under a 192 MiB cache cap per pack (a single picture past the cap is read
  each time and never kept; only the packs in use hold any). On a Pure race with both fetched packs
  on, NR74W's peaked at 189 MB and reTokyo's at 2 MB (2026-12-25). The front end's faces (menu rows, ticker, loading
  line) and its art (the menu frame, footer, arrows, the logo) draw from it too; a switch on the
  MODS page applies at once, without a restart. Off, a frame is byte-identical to
  the game without the mod. Rendering only: nothing reaches `World`, a snapshot or the LAN
  content fingerprint.
- **The load** says `texture pack <name>: N key(s)` in the load report and, when it ends, `N texture(s)
  replaced` in the log, both at `debug`, and `texture pack not used: <name>: <why>` at `warn` (the pack's
  `[games]` does not name this PSP disc, its `textures.ini` hashes another
  way, or it will not open). A source of another platform never reaches that line ("One platform each", above).
- `.zip` and folder alike are read in place; PPSSPP prefers `textures.zip` to a loose tree, so
  does the search. ZIM images (a later pack's format) are read, raw, zlib or zstd, RGBA8888,
  RGBA4444 and RGB565 (`docs/formats/ppsspp-texture-pack.md`, "ZIM images").

## A texture file: `oag-textures.toml`

A mod replaces a game's pictures with its own PNGs by the name the disc has for them, on Pulse
(PSP and PS2), Pure, HD/Fury, 2048 and Omega. No emulator is needed. The design and its reasons are
in [ADR-0135](../architecture/adr/0135-a-texture-file-names-pictures-as-the-disc-does.md); the
schema is `schemas/v1/textures.tosd`.

```toml
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd", version = "1.0.0" }

[wipeout-pulse]
"data/fe/images/pulse_logo" = "art/logo.png"

[wipeout-hd]
"data/environments/talons_junction/textures/adverts/ad_feisar" = "art/square.png"
```

The example mod `repainted` (`assets/mods/examples/repainted`) is one, with pictures drawn by
us. The file sits beside `oag-mod.toml`, one table per title. A mod with one needs no other key to be
offered, and it works with or without `[texture-pack]`. The MODS page switches it at once.

1. **Find the names on your own disc:**
   `oag-unpack textures <disc> <folder>` writes `<folder>/index.html`: a small picture, the size
   and the line to copy for every picture. The pictures are the game's: keep the folder to yourself.
2. **Write the lines** under your title's table and put the PNGs in the mod.
3. **Check them:** `oag-unpack textures <disc> --check <mod>` reports the lines that do nothing on
   that disc (a typo, a name of another title) and the PNGs the game refuses, and fails.

- A PNG keeps the disc picture's shape, at most 4096 a side and 16 MiB. A few of Omega's pictures
  are 8192 on the disc: give 4096 or less, which is drawn in their place, less sharp. A larger PNG
  is refused with a line in the log, and the disc's picture is drawn.
- Menu and HUD pictures are kept whole in video memory, several on one sheet: a 2048-wide logo
  took HD's menu sheet from 34 to 92 MB. Twice the disc's size is enough on HD, 2048 and Omega, up
  to four times on PSP and PS2 art. `--check` notes a larger one (the factors are chosen). Alpha means what the
  disc's alpha meant (on a 2048 hull it is glow, so an opaque picture there glows).
- Menu and HUD pictures read as on screen. A model's picture has the rows the model reads, which is
  how the listing shows it.
- `#XXXXXXXX` stands for a name the disc does not spell. It holds for one platform.
- `name@model` (PSP and Pure) picks the picture one model draws; `name:1` to `name:4` picks a skin
  block; `[wipeout-pulse.ps2]` beats `[wipeout-pulse]` on a PS2 disc.
- Of two mods that replace one picture the higher one wins ([mod order](#mod-order)).
- Still drawn from the disc: effect pictures (noise, shadow, sun flare, caustics and the like),
  particle sprites, the canvas atlases 2048's and Omega's menus cut pictures from, a few menu
  pictures Omega turns over itself, normal and light maps, and Pure's menu fonts. The listing
  offers none of them.
- It changes drawing only: no replay, record or LAN room compares it.

## Campaigns, pilots and tracks: `campaigns/`, `pilots/`, `tracks/`

A mod may carry custom campaigns, one file each under `campaigns/`; pilots for them
under `pilots/` (the pilot file's own format, `pilot.tosd`), which an event names by
file stem before the player's roster; and circuits under `tracks/` ([track
file](../formats/track-file.md): the `.track.toml` and the `.glb` it names), which an
event races with `file = "tracks/<name>.track.toml"`, or another installed mod's with
`file = "<mod id>:tracks/<name>.track.toml"`. A track file is raced from a
**folder** mod only, since its reader takes a path on disk. Every folder mod's
`tracks/*.track.toml` is also a row on RACE REMIX's CUSTOM title, on any title the mod
is for, so a mod may carry tracks and nothing else. On Pulse, HD/Fury
and Omega, RACE CAMPAIGN then opens a page listing the disc's campaign first and each
installed campaign after it. The format is [custom campaign](../formats/custom-campaign.md);
a campaign that does not compile, or names a disc this machine cannot open, is not
offered and the log says why. The MODS page's ADDS line names each campaign offered.
The worked examples live in their own repository, [`mod-examples`](https://github.com/OpenAntiGrav/mod-examples),
mounted at `assets/mods/examples` as a git submodule (`git submodule update --init`;
its tracks are in Git LFS). `example-campaign/` is NIGHT RUN: two tiers (six events and
five), the first drawn with locks and the second revealed as it opens, a mod pilot
(`pilots/rival.toml`), a track it bundles (`tracks/practice-octagon.track.toml`) and
Hillside out of `hillside/`, a track-only mod (`oag.hillside`). Both are for Pulse only:
Hillside's art borrows Pulse 03_Track's textures by name. The game run from the
checkout (`just play`) searches `assets/mods/examples` too, relative to the working
directory, so they are offered there; an installed game has no such folder, so copy
both folders into a mods directory to play them there. `OAG_MODS` replaces the whole
search path, examples included. **Track and model files never go into this
repository** (`just audit-leakage` refuses a tracked `.glb`, `.gltf` or `.blend`
outside `crates/trackfile/tests/fixtures/`): an example goes to `mod-examples`, a real
mod to a repository of its own.

## Menu rows: `menu.toml`

Checked against [`schemas/v1/mod-menu.tosd`](../../schemas/v1/mod-menu.tosd):

```toml
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod-menu.tosd", version = "1.0.0" }

[[entry]]
id = "garage"                 # unique across the whole menu
parent = "options"            # a top-level row's id, or "top" for the top level
after = "records"             # optional: a sibling under the same parent
kind = "submenu"              # "submenu" (needs target) or "action" (needs action)
label = "GARAGE"
string_id = "TEST_GARAGE"     # optional, resolved through the strings below
target = "records"            # an existing page of the menu tree
subtitle = "..."              # optional, with subtitle_string_id
```

Rules:

- **`parent` is a row id; there is no `children` key.** Ids of the rows a title's own
  menu can have: `campaign`, `racebox`, `options`, `records`, `extras` (Pulse and Pure show it); and the extras':
  `multiplayer`, `mods`, `quit`. A row attaches to a **top-level** row only. A parent the tree knows but this
  title's menu lacks places the row at the top level (the load report says so); an id
  nobody knows is an error.
- **Only existing things.** A row is a `submenu` to a page of `assets/ui/menu.toml` or an
  `action` of the closed set (`oag_ui::menu::Action::all()` in `crates/ui/src/menu/vocabulary.rs` is the source of truth; today `launch_race`, `quit`, `save_pilot`,
  `new_pilot`, `rename_pilot`, `delete_pilot`, `open_campaign`, `multiplayer_local`). An unknown action, page,
  parent, `after` or string id is an error naming the mod and the key. Such a mod is left
  out of the build and named in the load report; the game starts without it.
- **Strings.** `string_id` is looked up in the project's strings and the mod's own
  `strings/<language>.toml` (`[strings]` with `ID = { text = "...", human = false }`,
  `human` meaning a person wrote or approved the text; the file for the player's language,
  falling back to the literal `label`). The id must exist in English somewhere: ship
  `strings/english.toml`.
- **How it draws.** On Pulse, Pure and 2048 an attached row is drawn inline after its
  parent. On HD and Omega it is revealed below the parent tab while the parent or one of
  its attached rows has focus, with the pad (left and right step the top level, up and down
  step inside the family) and the pointer.
- **Settings live on the mod's detail page.** A top-level `settings = "<page id>"` names one of
  the mod's own pages as its settings page. The detail page's SETTINGS row opens it for the mod
  the MOD row is on (`oag_game::mods::settings_page`), BACK returns there, and it needs no `[[entry]]`
  to be reached; ADDS lists it. A mod's options go there, not on the main menu
  (`oag.slipstream`'s PORTAL VIEW does). A `settings` that names no page of the mod is a load
  error naming the key (`a_settings_key_naming_no_page_of_the_mod_is_refused`).
- **A page of its own.** A `[[page]]` (`id`, `title`/`title_string_id`, `[[page.entry]]` rows in the grammar of `assets/ui/menu.toml`) is added to the tree as `<mod id>/<id>`. An `entry` or a page row of the same mod names it by the short `id` (`target = "picker"`); a mod cannot name another mod's page, and a short id wins over a title page of the same name only for its own mod's rows. A page id is non-empty with no `/`. A page no row of the mod reaches, a `target`, `action` or string id that does not resolve, or a colliding page id is a load error naming the mod and the key (`page "picker" entry 0 target`). A template `choice` row (`values_from`, no values) on a mod page expands like any other (`a_template_choice_row_on_a_mod_page_expands_like_one_on_an_engine_page`). A `choice` row's list may be a closed query instead: `values_from = { query = "tracks_of", of = "<setting key>" }`. The queries are `titles_available`, `tracks_of`, `teams_of`, `variants_of`, `speed_classes_union`, `ai_difficulties`, `modes_of` and `custom_tracks`; `of` (only the `*_of` queries take one) names the setting whose value is the argument, empty meaning the booted title, and it must be the `setting` of a choice row on the mod's own pages or the mod is refused naming the row. `tracks_of`, `teams_of`, `variants_of` and `modes_of` with an `of` list the title that setting's value names (a title from `titles_available` or `craft_titles`) and are re-listed when the setting changes; with the title not openable here a row keeps its list. Each may name one more setting, its **companion**, which must also be a choice row's setting on the mod's pages and re-lists the row when it changes: `tracks_of` takes `craft_title` (under the CUSTOM title it lists the custom tracks, each greyed with the reason when its host disc is missing or that craft title cannot race it), `teams_of` takes `class` (the roster narrowed to the teams that author it; the title resolves as a craft title, so "Wipeout HD" with only 2048 here lists 2048's reshipped HD teams, ADR-0035) and `variants_of` takes `team` (that team's variants; without it, the title's first team's). `modes_of` takes `track_title`: it lists the booted title's race modes, less those the craft title `of` names cannot launch on that track title's circuits (Detonator, where its disc or a mod holds no data; `oag_game::title_lists::two_title_offers`). The craft's disc is read once, off the render thread; until then a mode that may need it is listed dimmed, "checking the disc", so a saved pick is kept. A companion on another query, or without an `of`, is a load error. The fixed name `craft_titles` (every title plus a craft title a guest roster stands for) and `race_modes` are also open to a mod row. A choice row may carry `default = "<value>"`: the value a `mod.<id>.<key>` row takes while nothing is saved for it, when its list offers it (with literal `values` it must be one of them). A mod cannot define a query. A mod page's `choice` row may carry `pinned` entries, each with `shows` or `label` (with `string_id`/`disc_string_id`), as an engine row does ([menus.md](../architecture/menus.md#a-row-pinned-by-another-pinned)). `item_page`, the engine's key for the MODS list, is refused on a mod page. A mod with a bad page is left out alone, listed with its error, and the game keeps running (`crates/game/tests/mods_pages.rs`). `just check-strings` holds a repository mod (`assets/mods/examples/*`, `assets/mods/official/*`) to its strings: every page title, row label and subtitle names a `string_id` whose English text is in the mod's `strings/english.toml` or, for a word an engine page shares (`OAG_RACE_MODE`, `OAG_MENU_BACK`), in the project's `english.toml` (`scripts/check-strings.py --mod DIR` checks one more folder). [ADR-0082](../architecture/adr/0082-a-mod-owns-pages-settings-queries-and-one-launch-action.md) supersedes ADR-0066 decision 4 for this.
- **Launching a race.** An `action = "launch_race"` row with a `launch = { ... }` table names where each input of the race is read from, by setting key: `track_title`, `track`, `craft_title`, `team`, `variant`, `mode`, `class`, `difficulty`. A key is an engine setting (`race.mode`, `race.class`, `ai.difficulty`) or a `mod.<id>.<key>` of the mod's own settings; a key nothing stores aborts the launch with its name in the log. An input left out is the booted title's own (no `track_title` races the booted disc's circuit). The engine keeps the rules for combining them: a CUSTOM track's host disc, the craft falling back to the track's title, a class no team authors, a class no controller drives. A `launch_race` row without `launch` is the ordinary RACE page's own launch, and only a `launch_race` row may carry `launch`. RACE REMIX's START row (the official mod `oag.remix`) is this action with its `mod.oag.remix.*` keys. A mod's attached `[[entry]]` rows cannot carry `launch` yet, only `[[page.entry]]` rows can. `crates/game/src/app/session/launch_keys/tests.rs` reads those keys off the mod's page and builds a Pulse craft on a Pure track and an HD craft on a Pulse track from them.
- **Not yet.** A mod cannot add a race mode.

```toml
[[page]]
id = "picker"
title = "PICKER"

[[page.entry]]
kind = "toggle"
label = "BLOOM"
setting = "mod.topaxi.example.bloom"

[[entry]]
id = "picker_row"
parent = "racebox"
kind = "submenu"
label = "PICKER"
target = "picker"
```

`assets/mods/oag-extras/` is the built-in example: this project's own RECORDS, MODS and
QUIT (and RACEBOX, OPTIONS and MULTIPLAYER where a title's menu has none), built into the
program, in the same format, carrying the project's own licence. A page with title-scoped
pickers and a launch is the official mod `oag.remix` below.

## Weapon tuning: `[weapon-stats]`

A mod may set attributes of a title's weapon tables
([ADR-0102](../architecture/adr/0102-a-mod-sets-weapon-table-attributes-by-name.md)):

```toml
[weapon-stats.elimination.leachbeam]
damage = 0.2
active_time = 5.0

[weapon-stats.elimination.shield]
time = 2.5
```

- **Which table.** `race` is the file the ordinary modes read (`WeaponStats_Race.xml`),
  `elimination` the one Eliminator reads (`WeaponStats_Elimination.xml`). The key names the file
  that was opened: an Eliminator on a title with no Eliminator table reads, and is patched as,
  `race`. Detonator's own table cannot be patched.
- **Which weapon and attribute.** The lowercase weapon names `[pickup]` uses (`rocket`,
  `missile`, `quake`, `cannon`, `turbo`, `shield`, `autopilot`, `plasma`, `bomb`, `mine`,
  `leachbeam`, `repulser`, `shuriken`, `disruptor`), then an attribute of that weapon's
  `<Stats>` in the file's own spelling (`active_time`, `slowShipFactor`). Only attributes the
  engine decodes are accepted (`oag_tables::weapons::patch::attributes`; the error lists them).
  An unknown table, weapon or attribute, a value that is not a finite number or a Cannon `rate`
  not above zero refuses the mod at load, by name. `rate` is rounds per second, as the file has it.
- **What happens.** The value replaces the attribute on the disc's own document before the one
  decoder reads it, so every other value is the disc's and the mod ships none of it. A patch
  never adds an attribute: one the block does not author (or a weapon the table does not hold) is
  not applied. Of two mods setting one attribute, the first in [load order](#mod-order) wins. The load report
  (`debug`) names every value set, with the disc's, and every one that was not applied.
- **Where.** (A simulation module's, `[effects]`, `[shaders]`, `[sounds]` and `[icons]` follow the
  same rule: on a cross-disc race the craft's title is matched, not the circuit's.) The titles the mod's `titles` admit (empty: every title), matched on a cross-disc
  race against the **craft's** title, whose table is the one read
  ([ADR-0112](../architecture/adr/0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md)),
  in every race of that
  table: single races and **the original campaign** alike (a weapon patch is not a rules module,
  which no original campaign runs), the attract demo and replays. A campaign's medal targets are
  unchanged. `[mod] network-races = false` keeps the patches out of LAN and online races; the
  default applies them to a network race that lists the mod ("Network races" below), and their
  values are part of its content hash.
- **Replays** list the mods that were on (id and release) and, for those that change what a
  rebuild computes, their content hash, which the rebuild mounts ([the replay file](../formats/replay-file.md),
  "Race mods"). Not their values.

## AI aim: `[ai-aim]`

A mod may set how this engine's own driver lines up an unguided weapon: the lean across the
road toward the rival it would shoot and the lead its trigger waits for
([`docs/gameplay/ai.md`](../gameplay/ai.md), "Per weapon" and "Aim by difficulty"):

```toml
[ai-aim.rocket]
pull = 0.5        # lean half as hard as the default 0.8
patience = 1.5    # wait 1.5 s for a led shot, not 3

[ai-aim.cannon]
lead = 0          # aim where the rival is, not where it will be
```

- **Which weapon.** `rocket`, `plasma` or `cannon`, the straight shots the driver aims by
  steering. A guided or dropped weapon is refused by name.
- **Which value.** One of `oag_ai::WeaponAim`'s, kebab-case: `pull` (0 to 1, the share of the
  way the lean goes toward the rival; 0 turns it off), `min-range` and `max-range` (units; the
  nearest and farthest rival the lean aims at; `max-range` unset leans as far as the driver
  shoots, and a mod can set it but not unset it), `lead` (0 to 1, the share of the rival's
  drift predicted), `max-flight` (seconds of flight a lead is trusted over), `lead-miss` (units
  a led shot may pass the rival by for the trigger), `patience` (seconds held the trigger waits
  for a lead), `lean-after` (seconds held before the lean starts) and `let-go` (seconds of a
  pressed shot's delay left when the lean lets go). Every value is finite and not negative;
  an unknown weapon or key, or a value out of range, refuses the mod at load, by name. A whole
  number is a value (`min-range = 60`).
- **What happens.** The values replace the defaults to make the base every difficulty
  degrades from: Elite (the default) and Ace fly them as set, Skilled and Novice scale
  `pull`, `lead`, `patience` and `lead-miss`
  (`oag_ai::Difficulty::aim_skill`: a share of the first three, a wider `lead-miss`), and a campaign cell's skill scale and an autopilot's
  level start from them too. Of two mods setting one value, the first in [load order](#mod-order) wins.
  The load report (`debug`) names each value with its mod (`ai aim: <id> sets rocket.pull =
  0.5`).
- **Where.** In every race of the titles the mod's `titles` admit (empty: every title) that our
  driver flies (on a cross-disc race the craft's title is the one matched). The original's driver (`Racebox` with the original AI, the original
  campaign's) never aims by steering and reads none of it. Like `[weapon-stats]`, the values
  change a race: they make the mod a race mod, they are part of its content hash, and a LAN or
  online race applies them unless `[mod] network-races = false` ("Network races" below).

## Tournament grid: `[tournament]`

A mod may let the player pick how a Tournament's second and later legs grid, with no module:

```toml
[tournament]
grid = "mod.oag.grid-order.order"   # a setting of this mod, the choice row that names the rule
```

The value of that setting (saved pick, else the row's `default`) names one of the engine's rules:

| Value | Order, front to back | The person's craft |
| --- | --- | --- |
| `overall standing` | total points over the legs so far; equal totals keep the order of the leg before | placed by points |
| `previous leg` | the finishing order of the leg before | placed by finishing place |

With no mod on, or any other value (a `warn` names the mod), the title's own rule stands: Pulse's
original keeps the field, grids the opponents by points and starts the person last
([grid.md](../ghidra/functions/psp-pulse-usa/grid.md#a-tournament-keeps-its-field-measured-2026-11-30));
HD/Fury, Omega and 2048 inherit it. The first mod in [load order](#mod-order) that is on, admits the title and
picks a known rule wins. The first leg is the title's own grid. The tie order is **chosen, not
measured**; before the first `advance` it is slot order with the person behind the opponents.

- **Which races.** Only the single-player Tournament, the campaign cells of the disc's campaign
  and a mod's: no LAN or online race has a later leg, so the mod is no race mod and
  changes no fingerprint or lobby listing.
- **Replays.** The order is recorded by value in the replay header (`tournament_grid` and
  `tournament_grid_places_people`), so a rebuild needs no mod.
- **Naming.** The setting must be the mod's own (`mod.<id>.<key>`), or the mod is refused at load.
  It is read when the tournament is launched, so a pick changed after that waits for the next one.

Worked example: `oag.grid-order` in [`mod-examples`](https://github.com/OpenAntiGrav/mod-examples),
off until turned on.

## Effects that take over a trigger: `[effects]` with `as`

`[effects]` names a mod's own particle effects ([mod-effect.md](../formats/mod-effect.md)). An entry
that is a path is an effect a module plays and that replaces nothing. An entry with an `as` plays on a
disc trigger in place of what the disc authors, with no module and no code:

```toml
[effects]
lock = "fx/lock.toml"                                      # a module plays it
rocket-flight = { file = "fx/Flight.toml", as = "rocket-flare" }
rocket-flight-ps2 = { file = "fx/FlightPS2.toml", as = { trigger = "rocket-flare", title = "wipeout-pulse", platform = "ps2" } }
trail = { file = "fx/trail.toml", as = ["trail-hitship", { trigger = "trail-hitship-red", title = "wipeout-pulse" }] }
```

- **The three forms.** `as` is a trigger name, a `{ trigger, title?, platform? }` table, or a list of
  either. `title` is a manifest slug, `platform` is `psp` or `ps2`. No `title` is every title in the
  manifest's `titles`, no `platform` every pressing.
- **Trigger names** are `oag_title::Trigger` in kebab case, listed in
  [`mod.tosd`](../../schemas/v1/mod.tosd) (`types.trigger-name`); a test holds the two equal. The rocket's
  are `rocket-flare` (rides the Rocket), `track-blast` and `craft-blast`. A trigger a title never fires
  stays silent.
- **Refused at load, naming the entry:** an unknown trigger, key or platform, a `title` outside the
  manifest's `titles`, a `platform` that title has no pressing for (only Pulse has `ps2`), an empty
  list, and two claims on one trigger with the same title and platform.
- **Which wins.** Within a mod the most specific claim: title and platform, then title, then platform,
  then neither. Between mods the first in [load order](#mod-order) that claims the trigger for this title and
  platform; the load report names each one left out.
- **Pictures.** A `texture` path is a file of the mod (a PNG, or an `OAGMASK` text mask); one the mod
  does not hold is looked up in the race's archives, which is how a `fallback/<title>/` entry answers.
  A disc texture (`{ entry, name }`) works as in any mod effect. A `shader` key does not: no module is
  loaded for a takeover. `axis` is not read: the trigger's own firing site aims the effect.
- **Which title decides** is the craft's, and which pressing the craft's disc's, so a RACE REMIX of a
  Pulse craft on an HD track takes Pulse's claims.
- **What it is not.** Render-side only: no hash, no network identity, no replay entry, so a LAN or
  online race draws it for the player who has it on, a campaign too, and the web build (which has no
  modules) draws it. A mod that also carries fallback entries, a module or weapon patches is a race
  mod for those ("Network races").
- A file that fails to read or parse draws nothing, the load report names it
  (`mod <id>: effect <name> left out: <why>`) and the trigger keeps the disc's effect.
- The MODS page's ADDS line reads **EFFECTS** for a mod that is on and takes over a trigger of the
  running title and platform.

Worked example: `oag.rocket-fx` in `OpenAntiGrav/official-mods`
([own-rockets.md](../rendering/own-rockets.md)).

## Official mods: `assets/mods/official`

The project's own features that the game runs without
([ADR-0083](../architecture/adr/0083-official-mods-are-a-public-folder-and-the-fingerprint-counts-race-changers.md))
live in the public [`OpenAntiGrav/official-mods`](https://github.com/OpenAntiGrav/official-mods)
repository, one folder per mod, mounted as the submodule `assets/mods/official`
(`git submodule update --init assets/mods/official`) and on the default search path. An
official mod is a mod: on unless `[mods] disabled` names it, switched on the MODS page, and
the engine names none of them.

- **`remix/` (`oag.remix`): RACE REMIX.** A REMIX row under RACEBOX (and so a tile on 2048's
  grid, `oag_game::boot::campaign2048::tiles_of`) opening the page `oag.remix/remix`: MODE
  (`modes_of` the craft and track titles),
  SPEED CLASS (`speed_classes_union`, default VENOM), AI DIFFICULTY (`ai_difficulties`,
  default ELITE, pinned to "no opponents" for a class no driver covers), TRACK TITLE
  (`titles_available`, with CUSTOM when the custom-track scan found a file), TRACK
  (`tracks_of`), CRAFT TITLE (`craft_titles`), TEAM (`teams_of` with the class), VARIANT
  (`variants_of` with the team) and START (`launch_race`). Every pick is saved under
  `[mod_settings."oag.remix"]`, its own and not the RACE page's. Turned off or absent: no
  REMIX row, no page, no 2048 tile and no CUSTOM title; campaign events and
  `--ballisticng-track` still race custom tracks. It changes no race, so the LAN fingerprint
  leaves it out. `crates/game/tests/official_remix.rs` builds every title's tree with it on
  and off.
- **`hd-medals/` (`oag.hd-medals`): HD Medals.** Off until turned on. Wipeout Pulse's Cell
  Selection draws each earned medal as Wipeout HD's own `Hexmedal_HD` frame
  (`[campaign-medals]` above) from a Wipeout HD disc on the search path; without one the
  swatches stay and the MODS page names the missing disc. Art only: it changes no rule, so the LAN
  fingerprint leaves it out.
- **`rebalance/` (`oag.rebalance`): Rebalance.** On by default; off on the MODS page plays the disc's numbers. Wipeout Pulse's Eliminator
  only, through `[weapon-stats]`: LeachBeam `damage` 0.2 (disc 0.5), `active_time` 5 s (10),
  `slowShipFactor` 0.6 (0.5, so the tether is a little easier to break) and Shield `time` 2.5 s
  (1); campaign events included. The disc's leech beam empties a full shield in under 3 s on
  half thrust, a long-standing complaint; a full rebalanced beam takes 70 energy of a full
  110 (`crates/raceplay/tests/rebalance_ground_truth.rs`). It changes a race, so it counts in the
  LAN fingerprint.
- **`detonator-pulse/` (`oag.detonator-pulse`): Pulse Detonator.** On by default. Detonator
  on Wipeout Pulse, which ships none ([detonator-pulse.md](../gameplay/detonator-pulse.md)):
  its layouts, scoring, weapon table, HUD layouts and two craft hulls of this project's own, as
  fallback entries (`fallback/wipeout-pulse/`, below). The engine offers a mode only where the
  data it names resolves, so turned off or absent, Pulse's MODE row has no DETONATOR and
  `--mode detonator` refuses. Detonator is single player, so it sets
  `network-races = false`: no LAN or online race mounts its entries, and it leaves the
  fingerprint alone (a player with it on races one without it).
- **`pure-campaign/` (`oag.pure-campaign`): Pure Campaign in Pulse.** Off until turned on. Wipeout
  Pure's campaign on Wipeout Pulse PSP as a custom campaign
  ([custom-campaign.md](../formats/custom-campaign.md)): RACE CAMPAIGN lists it as PURE, with
  Pulse craft on Pure's circuits, Vector left out, medal targets 3 % tighter than Pure's
  ([pure-campaign.md](../formats/pure-campaign.md)). No two neighbouring single-circuit hexes share a
  circuit, and each grid swaps two time trials for a Head to Head and a Speed Lap (Pure has neither;
  the Speed Lap targets are the time trial's divided by its laps). Needs a Wipeout Pure disc image
  (`needs-titles`); without one it is not offered. Data only: `campaigns/pure.toml`.
- **Delivery** (ADR-0083 decision 5): a checkout finds the submodule; the AppImage, tarball,
  Windows, macOS, iOS and Android builds ship the mods
  ([packaging.md](packaging.md#official-mods)). The AUR packages and the web build have none.

## Fallback entries: `fallback/<title>/`

Every file under `fallback/<title>/` of a mod that is on is an asset entry of that title, named
by its path under the folder: `fallback/wipeout-pulse/Data/XML/Foo.xml` is Pulse's
`Data\XML\Foo.xml` ([ADR-0100](../architecture/adr/0100-a-mod-carries-fallback-entries.md)).
`<title>` is the title's slug (`wipeout-pulse`, `wipeout-pure`, `wipeout-hd`, `wipeout-2048`,
`wipeout-omega-collection`), the spelling `titles` uses; a folder for a title the manifest's
`titles` leaves out is ignored. It works from a folder, a `.zip` and a `.oagmod`.

An entry answers only a name **no disc or DLC holds**: it is searched after the DLC packs and
before this project's own embedded fallback, and a player's `overrides/<title>/` file wins
over it. Several mods holding one name: the first in [load order](#mod-order) wins. The load report
names every entry a mod answered. A mod cannot replace disc data this way. The MODS detail
page's ADDS line reads **GAME FILES** for a mod that is on and holds entries for the running
title.

A mode that loads data of its own (Detonator) is offered on a title only where every entry it
names resolves, so a mod that carries a title's Detonator data turns the mode on there.

**`[mod] network-races`** (absent: `true`) says whether a LAN or online race may list the mod
("Network races" below). With it `false`, the mod serves single-player races only: it is never
listed or mounted in a network race (`oag_raceplay::Options::network`), so a player with it on
races one without it.

## Saved picks: `mod_settings`

A mod page row names `setting = "mod.<id>.<key>"`.
The pick is saved to `settings.toml` as a string:

```toml
[mod_settings."oag.example"]
track = "Vostok"
```

- **Own id only.** A row of mod `oag.example` may name `mod.oag.example.<key>` and nothing
  else (another mod's key, an engine setting such as `race.track`): the load refuses it,
  naming the mod and the key (`Definition::check_mod_setting`, called for every `[[page.entry]]` row as the page is added). The mod is left out alone and the game keeps running (`crates/game/tests/mods_pages.rs`). A mod id carries dots and a
  key never does, so the key is what follows the last dot.
- **Kept while off.** Turning a mod off on the MODS page deletes nothing; turning it on
  restores its picks. There is no cleanup and no size cap.
- **Restart.** The table seeds the menu's rows when the menu opens, so a pick survives a restart.
- **Settled.** When the menu opens and when a pick changes, a row's saved value that its list
  no longer offers becomes the value the row shows (its `default` while nothing is saved), and
  a changed pick re-lists the queries that read it, down the chain (`oag_game::title_lists::settle_queries`,
  `crates/game/tests/query_resolve_ground_truth.rs`). A row with an empty list keeps its saved
  value. So what a launch reads is what the page shows.

## Which files a checkout loads

A checkout's mods are read from disk at launch (`assets/mods/official`, `assets/mods/examples`,
both submodules), not built in, so a menu or manifest change needs no rebuild; only
`oag-extras` is compiled in. `git pull` moves no submodule: after a pull the game loads the old
mod files until `git submodule update`. Two lines make that visible:

- Each mod's load-report line names the commit of the checkout its folder is in,
  `oag.slipstream 1.0.0 (assets/mods/official/slipstream, git 0d2c1da)`
  (`oag_mod::checkout_head`, read from git's files, no `git` binary).
- At the first mod load the game warns for each submodule that is at another commit than the
  build's own commit pins (`oag_net::SUBMODULE_PINS`, from `git ls-tree` at build time; empty
  when the build was given its hash, an AppImage or `just test-data`):
  `assets/mods/official is at c6cd38a, this build's commit pins 0d2c1da: ...`.

## Mod order

Where two mods set one thing, the first in **load order** wins: a texture's picture, a weapon or AI
aim value, a craft, a string, an effect's trigger, a tournament grid, a fallback entry. A campaign's
own mod still wins over a title-wide one.

Without a choice it is the search order, with the texture packs trading places among themselves so
the newest dated leads (`oag_game::mods::order::arrange`). No file date is read. The player changes
it on [the MODS page](#the-mods-page) with the ORDER row; it is kept by mod id in `[mods] order`
of the settings file, one order for every title. A mod the list does not name (installed since)
stands where it would have by default, and an id no installed mod has does nothing. The built-in
mod takes no place in it.

A network race does not use it: every machine mounts the race's mods in id order, so the order a
room's players chose cannot make two machines simulate differently, and it is no part of what a
room compares. A replay records the load order its race mounted (`Header::active_mods`) and
rebuilds in that.

## The MODS page

Every title's main menu has a **MODS** row under OPTIONS (added by `oag-extras` like any mod row,
after RECORDS and before QUIT). It opens a list with one row per mod, name and `ON`/`OFF`, in
[load order](#mod-order) under the built-in; accept opens a mod's detail page and Square toggles it. The list, its
controls, its order and the pointer are in [the MODS page](../ui/mods-page.md).

The detail page has a **MOD** row that steps through the mods (built-in first, then each mod in
load order, then what did not open); an **ENABLED** row that turns the mod MOD is on on or off;
an **ORDER** row, `2 OF 7`, whose step moves that mod in the [load order](#mod-order) among the mods
listed (there only for an installed mod with another to be ordered against);
a **SETTINGS** row that opens that mod's settings page, there only while the mod is on and its
`menu.toml` names one (`settings`, below); and under them the lines for that mod: id, version
(marked BUILT IN for `oag-extras`), authors, licence (**NO LICENSE STATED** when the manifest has
neither `license` nor `license-file`; `see <file>` for a `license-file`) and what it added. Values
over 22 characters are cut with `...`. Where the page has no room for every line (Pulse: four
under the four rows), AUTHORS goes first, then VERSION, then LICENSE, then SENDS and HEARS, and ID last (`Listing::table_within`). A mod's ADDS line also reads **WEAPON TUNING** for a mod that is on with `[weapon-stats]` for the running title.

**Network races** ([ADR-0103](../architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md)).
A mod changes a race (a **race mod**) when it has `network-races` (absent: `true`) and one of: a
simulation module (`[extension] simulation = true`), a `tracks/*.track.toml`, a
`campaigns/*.toml`, `fallback/` entries, `[weapon-stats]` patches or `[ai-aim]` values. A mod of only pages, rows,
strings or pilots is not one.

- **The room lists them.** A LAN host, a player-hosted room and a server room (below) list every
  race mod the host, or the server room's creator, has on for the title: its **whole-mod hash**, its content hash, sim option
  picks, `id`, `name`, `version`, `authors` and `repository`. The **whole-mod hash is what a
  network race compares** ([ADR-0119](../architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md)):
  SHA-256 by path and content over every file a package of the mod holds, the manifest
  included (`oag_raceplay::race_mods::mounting::whole_hash`), so a folder, a `.zip` and an
  `.oagmod` of one mod are the same and a changed string or icon is another version. The content
  hash (modules, `fallback/`, `tracks/`, `campaigns/`, `[weapon-stats]`, `[ai-aim]`) is what a
  replay compares.
- **A joiner needs each listed mod installed, on or off.** The join check compares an overall
  hash (`oag_net::race_mods::overall_hash`) first; where that differs, every listed whole-mod
  hash must be installed. One that is not is refused and named: `YOU HAVE ANOTHER VERSION OF`
  when a mod of that id is installed, `YOU LACK THE MOD` when none is.
- **A LAN host sends the missing and differing ones** to a joiner who says yes
  ([ADR-0118](../architecture/adr/0118-a-lan-host-sends-its-race-mods.md)), when each names an SPDX
  `license` that lets a copy be handed on (permissive or Creative Commons; not the GPL family, MPL, a
  `license-file` or none) and is not a texture pack. `guest/`, `target/`, `node_modules/` and
  dot-files stay behind unless the manifest names a file there, and a mod holding a symbolic link is
  not sent. What arrives is held in memory for that one race and never written to disk; the
  joiner's own copy is neither changed nor mounted. A server and online rooms send nothing.
- **The race mounts the host's set** and the mods that are on and change no race, for that race
  only; the player's switches are not written.
- **A LAN race runs the simulation modules of that set, an online race runs none**
  ([ADR-0121](../architecture/adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md)),
  a module the host sent included. They run under the host's `sim` picks; `view` rows are each
  player's own. A build without the module host (the web page, iOS) cannot join a LAN race with
  such a mod: the list says `THIS BUILD CANNOT RUN MOD CODE` and names it. There is no switch for
  online races ([what the sandbox stops](../architecture/wasm-extensions/sandbox.md)).
- **A recording of the race lists the same entries** and replays the same way on a machine that
  has them installed, on or off. A single-player recording lists the mods that change its load
  (`network-races = false` ones too) and those whose module ran, not a track or campaign it did not
  use ([the replay file](../formats/replay-file.md), "Race mods").
- **The online room list** shows a room, player-hosted or the server's, whose mod you lack,
  or have another version of, dimmed, with the mod named; a join is refused.
- **A server room** ([ADR-0120](../architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md))
  races the race mods its creator has on. The folder `oag-server lobby --mods DIR` names is what
  the server **can** race, not what it races: a mod there is raced when the creator has it on and
  the two copies are the same file for file, a mod shipping off included. A mod the folder lacks,
  or holds another version of, makes no room and is named; a mod with an `[extension]` is left out
  (the server runs no mod code) and named to the creator. A creator with nothing on gets a room
  without mods. **Do not edit a manifest in that folder**: the server's copy would be another
  version than every player's
  ([ADR-0119](../architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md)).
  The lobby's referee re-simulates a player-hosted race that lists mods only when its own folder
  holds all of them.

**Turning a mod off** ([ADR-0078](../architecture/adr/0078-a-mod-is-turned-off-by-id-live-and-the-built-in-never.md)):

- It is stored by id as `[mods] disabled = ["oag.hillside"]` in the settings file. A mod
  installed later follows its manifest's `default-enabled` (default `true`; `false` ships it
  off); an id no installed mod has is kept. A mod that ships off and is turned on is stored
  as `[mods] enabled = [...]`. `oag_game::mods::switch` writes it, and a switch that equals the default is not stored.
- An off mod adds nothing: no menu rows, no strings, no campaigns, no pilots, no tracks on a
  CUSTOM title, and it is left out of the LAN content fingerprint (as is any mod that changes no race, below). It stays on the MODS
  list, its detail page's ADDS line reading **NOTHING, TURNED OFF**, so it can be turned back on. The gate is
  one place, `oag_game::mods::Mods` (`player()` and `build()`).
- **A live LANGUAGE pick rebuilds the tree through the same call** (`oag_game::menu_tree::rebuilt`,
  shared by the switch and `Session::resupply_language`), so a mod row and the MODS page
  read the new language's `strings/<language>.toml` at once and the menus reopen on the
  same page and row, **and the same mod on the MOD row**: that row is stored nowhere, so
  `Session::model_where_stood` (behind `reopened_menu` and the MUSIC pool's rebuild
  `poll_music_pool`, which runs when a music scan lands, and under load that is after the
  player has picked a mod) reads it off the old model (`oag_game::mods::selection`) and puts it
  back on the new one (`mods::reseat`). A rebuild that forgot it moved the row to the first mod,
  and the next switch pressed acted on the wrong mod. Helpers:
  `crates/game/tests/mods_page.rs`, `a_menu_built_again_keeps_the_mod_the_row_was_on`. The call
  sites only show under load: eight copies of the `--drive` script of the drive test
  `the_mods_page_turns_a_texture_pack_on_and_off_and_the_front_ends_faces_follow_live` run at
  once over `stress-ng --cpu 40` failed 2, 4 and 5 times in 8 before the fix (the last two on a
  build logging the rebuild) and 0 times in 16 after; the drive test alone passes in about 5 to
  13 s, and the first rebuild always finds the MOD row on `oag.extras`, which is why only the
  late one hurts.
  A language the mod ships no file for reads its English, as at boot.
  `crates/game/tests/mods_menu.rs` runs the rebuild for two languages and with a mod on and off;
  the `Session` wiring itself has no test surface (it needs a GPU), see "Switching language
  without relaunching" in `docs/architecture/menus.md`.
- **Wasm extensions follow the switch at the next race load**, not at once: a race looks for
  its rules modules through `Mods::player()` as it loads (`oag_game::mod_extensions::attach`,
  called from `Session::launch_race` with the saved set), so an off mod's module is not found,
  and a race already parked keeps the modules it started with.
- **It applies at once.** The menus are rebuilt as a boot builds them and reopen on the page the
  switch was made on, with BACK leading where it led; the list keeps its order and scroll. A race parked under the menus keeps what it started with.
- **`oag-extras` cannot be turned off**: it carries OPTIONS, this page's row and QUIT. Its
  switch holds one value, **ALWAYS ON**. A candidate that never opened has one dimmed OFF:
  there is nothing to switch.
- **A campaign that races a track of a mod that is off or missing is left out whole**, the log
  names the reason (`mod "oag.hillside" is turned off on the MODS page`), and its mod's entry
  gains a line: **NEEDS HILLSIDE, OFF**, or **NEEDS &lt;id&gt;, MISSING**. Another campaign that
  does not compile gets a **LEFT OUT** line naming its file.

A candidate the search left out (a broken zip, a duplicate id, a mod for another game version) and
a mod whose rows did not fit the menu are listed too, **dimmed, with the error in the note line
under the rows** and no detail lines: the mechanism a custom track that will not load uses. It
is the same list the boot load report is written from (`oag_game::mods::Built::listing`); a mod
turned off is a line of its own there. A flat-list front end (Pulse, Pure, 2048) draws the pages
as pages; HD and Omega reveal MODS below OPTIONS with the pad or pointer. `just mods-list`
(`oag-mod`) does not read the game's settings and lists every mod it finds.

## Event channels: `[channels]`

A mod's modules and a track's triggers send each other events over named channels
([hooks.md](../architecture/wasm-extensions/hooks.md#events-between-mods-emit-and-mod)):

```toml
[channels]
publishes = ["oag.checkpoint-circuit/checkpoint"]   # what its modules may `emit` on
listens = ["oag.other/open"]                        # what it hears (for the MODS page)
```

Names are `<mod id>/<name>` (lowercase letters, digits, `-`, `_`; the id may also carry `.`; at
most 64 bytes). A published name starts with this mod's own id; a malformed, repeated or foreign
one, or more than 32 of a list, refuses the mod at load naming the key
(`channels.publishes`, `channels.listens`). A mod whose id hashes to the track's sender key (0) is
refused too. `schemas/v1/mod.tosd` has the table. A module's `emit` on a channel its mod does not
publish, or more than 4 `emit`s a tick, faults it for the race, naming the rule.

The MODS page shows a **SENDS** line (the mod's published channels and those of its track files'
`[channels] publishes`) and a **HEARS** line, and a **NO ONE SENDS** line naming each channel the mod
listens to that no mod that is on (or track file of one) sends. A warning, never a refusal: the
sender may simply be turned off. Turned-off mods show neither line.

## Simulation modules: `[extension]`

The API reference of the guest SDK (`oag-ext`) and its ABI (`oag-ext-abi`) is
<https://openantigrav.pages.dev/mods/sdk/>, generated from the crates' rustdoc by
`just sdk-json`; `just check-sdk-docs` keeps their doc links whole.

A mod may carry one WebAssembly rules module that runs in every race it is on for
(its `titles`), except the original campaigns:

```toml
[extension]
simulation = true        # required with a rules module
api = 1                  # the ABI the module was built against
memory_pages = 2         # its maximum memory, 64 KiB pages (1 to 256; default 16)
state_bytes = 16         # optional: its state blob, at most 1,024 bytes; the module's `oag_state_len` is the default

[extension.rules]
module = "ext/wall_penalty.wasm"
```

A mod may instead (or also) bind a module to one of its own track files:

```toml
[extension.track]
module = "ext/hillside_rain.wasm"
track = "tracks/hillside.track.toml"   # a .track.toml of this mod; the module runs only there
```

It needs `simulation = true` too, loads only in a race of that file (never a disc circuit)
and may send the same commands as a rules module, including the race-wide `set-weather`,
`set-sun` and `grade-sky` outputs. Hillside's rain is one.

A mod may ship text and images for its module's HUD: its own `strings/<language>.toml`
(the same files its menu rows use, English the fallback) and `[icons]` (`name = "path/in/the/mod.png"` or `.svg`). A module's
`hud_string` and `hud_mod_icon` name them, and `raise_mod_warning` names one to show in the incoming-weapon warning slot (Pulse; it faults the module for a name the mod does not declare); an icon that is missing or unreadable draws
nothing and the load report names the file and the error. An SVG is rasterised at load, on the
load thread, and again on a worker when the window size or Safe Area changes, at the
pixel size the pickup slot is drawn at, and the warning slots on a title that draws them (`oag_hud::svg`); nothing is drawn as a vector per
frame. `<text>` draws nothing (the text stack is not built in; convert it to paths) and an
`<image>` is never read. Pixel-art icons stay PNGs: a PNG is drawn as authored.

A simulation module can also change the title's HUD through outputs that are never
hashed: `hud-tint`, `hud-shake` and `hud-bar-extra` on a HUD element (`Speed`, `Thrust`,
`Energy`, `Pickup`, `Position`, `Lap`, `Time`; the pickup is shaken but coloured by `pickup-look`), and `hud-text` and `hud-icon` at one of
nine anchors of the HUD grid, up to 32 per slot per tick. Re-send each every tick it
should hold; a title with no widget for an element draws nothing. Energy Turbo's pickup look
is its manifest's `[pickup]`, shows its added thrust as a red share of the speed bar (`Speed`; Pulse has no
thrust bar, and `Thrust` draws nothing there) and shakes the energy bar while it drains. Guests format times with
`oag_ext::Line`. The commands are in
[docs/architecture/wasm-extensions/](../architecture/wasm-extensions/README.md).

A mod that hands out a pickup of its own (`give-pickup`, `pickup-roll`) declares its look in
`oag-mod.toml`, and is faulted for the race at the first such command without it. Each mod
with a `[pickup]` has its own pickup kind (at most 32 a race), so two such mods run side by
side:

```toml
[pickup]
icon = { title = "turbo" }       # the title's own icon for a weapon, or { mod = "<key of [icons]>" }
colour = { rgba = "E0202080" }   # RRGGBBAA, or { title = "shield" }: the title's own backdrop row
```

`title` is a weapon (`rocket`, `missile`, `quake`, `cannon`, `turbo`, `shield`, `autopilot`,
`plasma`, `bomb`, `mine`, `leachbeam`, `repulser`, `shuriken`, `disruptor`); a bad weapon, a
`mod` that is no key of `[icons]` or an `rgba` that is not eight hex digits refuses the mod by name.
The title's fade-in, overshoot, size pulse and fade-out play on it (Pulse, HD, Omega). Pure has no
backdrop widget, so a colour draws nothing there; 2048 keeps its backdrop as authored. A module can
override the look per tick with `pickup-look`.

A rules module also sees every weapon hit on a craft (`hit{slot, amount, weapon}`, an
absorbed one included, with the craft's `shielded` flag) and can start, hold and end the
title's Shield (`give-shield`, `hold-shield`, `clear-shield`): enough to write a breakable
armour. See [wasm-extensions](../architecture/wasm-extensions/README.md#breakable-armour-from-the-shield-2026-10-30).

**The example of triggers, track properties, HUD text and the AI hook is
`checkpoint-circuit/`** in the mod examples (`oag.checkpoint-circuit`): a track of its own
whose pit lane is a fork in the spline, built by `checkpoint_circuit.py` in Blender, and a
track module that reads `mod_checkpoint` off its checkpoint triggers and `mod_pit` off its pit
trigger and pit-lane path, drains a craft's energy past its checkpoint clock, recharges it in
the pit lane, draws the clock and `RECHARGING` from its own `strings/english.toml`, and sends
an AI craft low on energy down the pit lane with `prefer-route{slot, route}`: the host still
throws the fork's coin and the AI drives the route with the player's physics; the module only
picks the way. See
[wasm-extensions](../architecture/wasm-extensions/README.md#and-checkpoint-circuit-2026-10-30).

The game runs modules through its `extensions` feature, on by default on Linux,
Windows, macOS and Android (`cargo run --release -p oag-game`, `just play`, `just apk`).
`OAG_NO_EXTENSIONS=1 just play` or `--no-default-features` builds without it; the web
build and iOS always do (the browser's own engine and a Pulley build for iOS are not
built yet). `just play --interpreter` (or `OAG_PLAY_FEATURES=wasm-interpreter`) runs the
mods on wasmtime's Pulley interpreter instead of Cranelift, to compare the two; it
implies `extensions`, and the load logs the engine at `debug`. A build without it runs no module, and its boot log says so for
each mod that ships one.
The manifest is read with the others; the `.wasm` is opened only by the race that
runs it, and one over 1 MiB is refused. No module runs in an original campaign or an online
race; a LAN race runs the host's. A race running a
module is MODDED: it records its inputs, and the replay header names each module with its
SHA-256, but sets no ghost. Every replay also lists each mod that was on, data-only ones included,
and playing it with other mods on names the difference ([replay file](../formats/replay-file.md),
"Active mods"). The ABI, the event and the command are in
[docs/architecture/wasm-extensions/](../architecture/wasm-extensions/README.md)
("What is built").

**Write a module on the guest SDK, `oag-ext` (`crates/ext`), first.** It is the
whole interface a Rust mod needs: implement `oag_ext::Extension` (a `tick` reading an
`Observation`, updating the state, sending commands through a `Reply`), declare the
state with `oag_ext::blob!`, and name the type in `oag_ext::export!`. No offsets, no
codes, no `unsafe`; a command for an empty slot does not compile, and the common
mistakes the host would fault on come back as `Err(Refused)`. The state's length is
exported as `oag_state_len`: it is the length when `state_bytes` is left out, and must equal it when written. With the SDK's
`test` feature as a dev-dependency, `oag_ext::test::Race` runs the mod's `tick`
natively under `cargo test`, with no wasm toolchain. Build with
`cargo build --release --target wasm32-unknown-unknown`, a 16 KiB stack
(`-C link-arg=-zstack-size=16384`) and `panic = "abort"`.
`assets/mods/examples/wall-penalty/` (one event, one command) and
`assets/mods/examples/energy-turbo/` (a pickup of its own) are the worked examples.
Copy either one's `guest/` to start inside a `mod-examples` checkout; elsewhere, point
its `oag-ext` dependency at your engine checkout's `crates/ext` (the example's is a
relative `path` into the engine the submodule sits in).

**A track's own properties.** A track file can carry numbers for a mod on its speed
pads, weapon pads, triggers and itself (a `mod_<name>` custom property in Blender,
[track file](../formats/track-file.md#properties-and-triggers-for-simulation-mods)); the
engine gives them no meaning. Read one with
`obs.track().speed_pad(pad).and_then(|p| p.prop(oag_ext::prop!("boost")))`, and hear
entries as `Event::SpeedPad`, `WeaponPad`, `TriggerEnter` and `TriggerExit`. The SDK's
track buffer is 32 KiB of zeroed memory: with a 16 KiB stack, `memory_pages = 2` holds
it. `Reply::scale_pad(pad, factor)` (race-wide, held) and `scale_slot_pads(&craft,
factor)` (this tick) scale a pad's push, both in `[0, 2]`
([what they scale](../architecture/wasm-extensions/README.md#and-track-properties-2026-10-30)).

A module built for another layout revision of ABI 1 is refused at load, by name
(`built for ABI 1 rev N, this host is ABI 1 rev M`): rebuild it against the SDK of
the engine you run. A module in another language writes the buffer itself; the layout
is `oag-ext-abi`'s (`crates/ext-abi`), and its `oag_abi` must return
`(1 << 8) | REVISION`.

## Packaging

Entries may be **stored, deflate or zstd** (zip method 93); the reader takes all three.

| Method | Use it for | Why |
| --- | --- | --- |
| zstd | text (TOML, XML), `.glb`, raw data | smallest, and fast to read |
| stored | PNG, OGG and anything already compressed | compressing it again gains nothing |
| deflate | when only stock zip tools are to hand | every tool reads it |

Writing:

- **`just pack-mod <folder>`** (or `oag-mod pack <folder> [-o file]`) writes a `.oagmod` with
  zstd entries at level 19 and stores `.png`, `.ogg`, `.jpg`, `.webp`, `.mp3`, `.opus`, `.zip`
  and `.zst`. The manifest is the first entry. It checks the manifest first.
- Python 3.14 `zipfile` with `ZIP_ZSTANDARD` writes zstd entries this reader opens.
- Info-ZIP `zip -r`, `7z a -tzip`, `jar` and `bsdtar --format zip` write deflate or stored
  entries, all of which were opened by this reader (2026-10-12). 7-Zip 26.04 cannot write
  zstd into a zip (`E_NOTIMPL`).

Reading what `pack-mod` wrote, for a check: 7-Zip 26.04 (`7z t`), `bsdtar -tf` (libarchive
3.8) and Python 3.14's `zipfile` read it; **Info-ZIP `unzip` 6.0 does not** (it skips the
entries as an unsupported method). Pack with deflate when a player must unpack with `unzip`.
