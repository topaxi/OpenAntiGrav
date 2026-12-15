# PS3 disc images: encrypted regions, and why an encrypted image is refused

**Decision (2026-12-15): this project does not decrypt PS3 discs**
([legal](../overview/legal.md#no-circumvention)). An encrypted redump image is
recognised and refused by name; a **decrypted** image of your own disc, or an
extracted game folder, is what the engine reads. Until 2026-12-15 `oag-disc` read
an encrypted image in place with a per-disc key; that reader, the key lookup and
the key prompt are gone, and so are the cipher constants this page used to print.
What stays is the layout, because the engine has to tell the two kinds of image
apart.

**Confidence: 94** for the layout and the detection below: the region table was
checked against the ISO 9660 extents on a real disc, and the detection was run
on both pressings of the same disc (the encrypted redump image and its decrypted
copy).

Applies to [`hdfury-ps3-eu.iso`](../reverse-engineering/source-images.md#hdfury-ps3-euiso---wipeout-hd--fury-ps3)
(encrypted, as dumped) and `hdfury-ps3-eu-dec.iso` (decrypted by other means),
the only PS3 images this project holds.

## There are two layers, and they are unrelated

Confusing them wastes a lot of time, so state them separately.

| Layer | What it covers | What opens it |
| --- | --- | --- |
| **1. Disc** | Whole 2048-byte sectors, in the spans the disc declares encrypted | A per-disc key this project does not take |
| **2. File** | `EBOOT.BIN`, `.sprx`, `.self`, and `.edat` for digital titles | Console **SELF keys**, the same for every disc |

This page is layer 1 only, and only to the extent of recognising it. Layer 2 is
a separate problem with a different set of keys.

## The region table lives in sector 0

Big-endian throughout.

| Offset | Size | Field |
| --- | --- | --- |
| `0x00` | 4 | Count of **plain** regions, `n` |
| `0x04` | 4 | Zero |
| `0x08` | `8n` | `n` pairs of `{first_lba, last_lba}`, inclusive, ascending |

The pairs cover only the plain regions; every gap between one pair's `last_lba`
and the next pair's `first_lba` is an encrypted region. The first pair starts at
sector 0 and the last one ends at the final sector of the volume, so the table
tiles the whole image with no slack.

**Do not read this table as a statement about the file in front of you.** It is
copied through decryption verbatim - a decrypted image still says its `.psarc`
span was encrypted, because on the disc it was. Sector 0 tells you the disc's
layout, never the file's current state. `oag_disc::ps3_regions::classify` and
`scripts/ps3iso.py` distinguish the two with the check below.

Reproduce with:

```sh
python3 scripts/ps3iso.py map data/images/hdfury-ps3-eu-dec.iso
```

### Wipeout HD / Fury's layout

Three plain regions, so `n = 3` and the table holds six bounds.

| Sectors | Bytes | State | Contents |
| --- | --- | --- | --- |
| `0x0`-`0x75f` | 3,866,624 | plain | `PS3_DISC.SFB`, `PARAM.SFO`, icons, `PIC0`-`PIC2`, `PS3LOGO.DAT` |
| `0x760`-`0xecabf` | 1,981,480,960 | **encrypted** | `DATA00`-`DATA06.PSARC`, `DFEngine.sprx`, `EBOOT.BIN` |
| `0xecac0`-`0xed03f` | 2,883,584 | plain | `TROPHY.TRP` |
| `0xed040`-`0xed4df` | 2,424,832 | **encrypted** | `USRDIR` copies of `ICON0.PNG`, `ICON1.PAM`, `PIC1.PNG` |
| `0xed4e0`-`0x10d4ff` | 268,500,992 | plain | `PS3UPDAT.PUP` |

**Every region starts at a file boundary**, and every file lies wholly inside one
region - checked by parsing the ISO 9660 directory records and comparing extents
against the table, which is an independent source agreeing with it rather than a
re-reading of it. Region *ends* are not file ends: each carries a few sectors of
padding before the next region begins, 8 past `TROPHY.TRP` and 32 past
`PS3UPDAT.PUP`. That is also why
the firmware update payload and the trophy pack are in the clear: they are not
the publisher's content to protect.

## How an encrypted image is told from a decrypted one

`oag_disc::ps3_regions::classify` reads sector 0's table, and for an image that
declares an encrypted gap it walks the ISO 9660 directory (which sits in a plain
region on every real disc) and looks at the files that start inside a gap:

- a file with a same-name, same-size twin in a plain region must read as the
  twin's whole first sector (this disc ships `ICON0.PNG`, `ICON1.PAM` and
  `PIC1.PNG` twice, under `PS3_GAME` and under `PS3_GAME/USRDIR`);
- otherwise `.PSARC`, `.PNG`, `.SPRX`, `.BIN` and `.PUP` must start with their
  format's magic.

Every target must pass for the image to be `Ps3State::AlreadyPlain`; one that
does not, a directory that will not walk, or no target at all, is
`Ps3State::Encrypted`. The table is never the decision: a decrypted copy keeps
it. An image with no table or no gap is `NotEncrypted`. The targets are built
from the ISO listing, not from HD file names. Ground truth:
`crates/disc/tests/ps3_refusal_ground_truth.rs` (the encrypted image is
`Encrypted`, the decrypted copy `AlreadyPlain`) and the unit tests in
`crates/disc/src/ps3_regions/tests.rs`.

An encrypted image still **identifies**: `PS3_DISC.SFB` is in a plain region, so
`oag-unpack info` and the chooser read its serial (`BCES-00664`) and name it in
the refusal row. Nothing else on it reads.

**What a player sees.** The chooser lists the image as `WILL NOT OPEN` with the
refusal text, a direct boot (`oag-game <image>`) shows the same row and logs it
at `warn`, and the web page says it before booting: "This PS3 image is
encrypted. OpenAntiGrav needs a decrypted image or extracted game folder from
your own disc." (`OAG_LAUNCHER_ENCRYPTED`). No fallback tries a key.

## What is still closed

**`.psarc` is read** from a decrypted image or folder (see [psarc](psarc.md) for
the format and [hd-status](hd-status.md) for what is inside, largely the PSP's
own asset pipeline byte-swapped).

What is still closed on the asset side is the PS3-specific half: `.rcsmodel`
(all the render geometry), `.rcsmaterial`, and `.gtf` textures. Everything below
is about the executable, which is a separate half of the layer-2 problem.

**Layer 2 on `EBOOT.BIN` turned out to be free.** `rpcs3 --decrypt` writes a real
PPC64 ELF using keys RPCS3 carries, with no firmware install - it prints
`Missing Firmware` and works. That ELF is imported, analysed and partly named:
see [`docs/ghidra/functions/ps3-hdfury-eu/`](../ghidra/functions/ps3-hdfury-eu/)
and, for the import procedure, [toolchain.md](../reverse-engineering/toolchain.md#ps3).

`DFEngine.sprx` is still closed, for a different reason than encryption: its ELF
type is `0xffa4` (`ET_SCE_PPURELEXEC`, a relocatable PRX) and Ps3GhidraScripts
does not support relocations.

## System art

`PS3_GAME/PIC1.PNG` (1920x1080) is the background the console shows for the disc
and `PS3_GAME/ICON0.PNG` (320x176, RGB, no alpha) its icon, which carries the
logo: HD/Fury's `PIC1.PNG` has no wordmark. `PIC0.PNG` (1000x560) and `PIC2.PNG`
(310x250) are also there and are not used. `oag_source::art` reads the first two
through the same reader as the archives, for the
[title chooser](../ui/launcher.md). Confidence 95: decoded and looked at
(2026-11-27).

## See also

- [PSARC](psarc.md) - the container this layer gets you to
- [HD status](hd-status.md) - what is in it, and how much already parses
- [Format index](README.md) - the `.psarc` and SELF rows
- [Source images](../reverse-engineering/source-images.md) - this disc's entry
- [Legal](../overview/legal.md) - why no key, no decryption and no content
