# `.bik`: Bink video, which is what Wipeout HD's movies are

**Status: container understood, codec deliberately not implemented.** The
header is read by [`oag_video::bik`] and validated against all 37 files on the
disc; the pictures inside are decoded in process by FFmpeg's `bink` decoder, a
frame at a time as the movie plays ([ADR-0105](../architecture/adr/0105-movies-decode-in-process-as-they-play.md)).

The disc is `hdfury-ps3-eu-dec.iso`, serial `BCES-00664`,
[layer-1 decrypted](ps3-disc.md); everything is read through the
[`.psarc` reader](psarc.md). This page is the format half of
[hd-status](hd-status.md), whose table listed `.bik` among the extensions
nothing read.

## The headline

| Question | Answer | Confidence |
| --- | --- | --- |
| What is the container? | RAD's Bink 1, `BIKi` on **all 37** files | 92 |
| Byte order? | **Little-endian**, on a big-endian console | 92 |
| Does the header layout close? | Yes - three arithmetic invariants, 37 of 37 | 92 |
| Does it decode? | Yes, in process through `libavcodec`; all 12,094 pictures match the `ffmpeg` executable | 94 |
| What is in the logo reel? | The Studio Liverpool ident, 8.86 s of it | 94 |
| Is a pure-Rust decoder available? | One exists and its **licence excludes it** | - |
| Does the game draw one? | **Yes.** `Studio Logo` plays the reel on HD's own boot | - |
| Is the audio played? | **Yes**, since 2026-09-21 - track 0 of however many, through `libavcodec` - see [below](#the-audio-is-inside-the-video-file) |
| Is any of this verified under an emulator? | **No.** Nothing on this page is | - |

## Reading it yourself

```sh
just test-data                     # runs crates/game/tests/hd_movie_ground_truth.rs
python3 scripts/psarc.py cat \
    'data/images/hdfury-ps3-eu-dec.iso:PS3_GAME/USRDIR/DATA02.PSARC' \
    /data/fe/images/studioliverpool.bik > /tmp/logo.bik
ffprobe -hide_banner /tmp/logo.bik
```

`fd` and `rg` respect `.gitignore` and return nothing under `data/`; use
`/bin/ls`, `find` or `grep`, or pass `--no-ignore`.

## The layout

```text
+0x00  u8[3]    "BIK"
+0x03  u8       revision; 'i' on all 37 shipped files
+0x04  u32le    file length minus 8
+0x08  u32le    frame count
+0x0c  u32le    largest frame, in bytes
+0x10  u32le    frame count, again
+0x14  u32le    width
+0x18  u32le    height
+0x1c  u32le    frame rate numerator
+0x20  u32le    frame rate denominator
+0x24  u32le    video flags; zero on all 37
+0x28  u32le    audio track count, `n`
+0x2c  u32[n]   largest decoded audio frame, per track
       u32[n]   audio flags, per track: sample rate in the low half
       u32[n]   track id, per track
       u32[f+1] offset of each frame, and the end; bit 0 is a keyframe flag
```

The three per-track arrays are parallel and in that order, which is the part a
reader can get wrong without noticing - see the third invariant below.

Audio flags, in the high half of the word:

| Bit | Meaning | All six shipped tracks |
| --- | --- | --- |
| `0x4000` | 16-bit samples | set |
| `0x2000` | stereo | set |
| `0x1000` | the DCT codec rather than the RDFT one | set |

Independently confirmed: `ffprobe` reads the same tracks as
`binkaudio_dct, 48000 Hz, stereo`, which is two readings of one field agreeing.

## It is little-endian on a big-endian console

**This is the one thing about the file a reader of this repository will expect
to be wrong.** Every other HD payload is Pulse's format byte-swapped - `XXEV`
against `VEXX`, `WOtd` against `dtOW`, which is the finding
[hd-status](hd-status.md#the-headline) is built on - and `oag_bytes::ByteOrder`
exists to carry that. A `.bik` is not: `+0x14` reads `80 07 00 00` and the
picture really is 1920 pixels wide.

The reason is that Bink is not Sony's or Studio Liverpool's. It is the authoring
tool's container, written once on a PC by RAD's encoder and shipped unchanged,
so `oag_video::bik` takes no byte order and never will. Confidence **92**:
read the other way, every field on every one of the 37 files is nonsense
(`0x80070000` pixels wide), and the three invariants below could not close.

## Three invariants, 37 of 37

Measured over every `.bik` entry in all seven archives, and asserted by
`every_bik_on_the_disc_reads_its_own_header` in
`crates/game/tests/hd_movie_ground_truth.rs`:

1. **The length at `+0x04` plus 8 is the entry's real size.** 37 of 37.
2. **The count at `+0x10` repeats the count at `+0x08`.** 37 of 37.
3. **The first entry of the offset table, keyframe bit masked off, lands
   exactly where this layout says the header ends.** 37 of 37.

The third is the load-bearing one, and it is why the score is not lower. It
walks *past* the three variable-length per-track arrays, so it can only agree
when the track count, the array order and the array widths were all read right -
and 31 files have no tracks where 6 do, so it is tested against both shapes
rather than one. A reader that had the arrays in the wrong order, or read two
of them where there are three, would land somewhere else on all six.

**Confidence 92**, which is the rubric's "exact agreement across many real
files" band. It falls short of 95 because nothing has been seen to *consume*
these files on a PS3: no emulator capture exists, and the executable has not
been read for the loader.

## What is on the disc

37 files, 101.2 MiB, all `BIKi`, in three populations:

| What | Count | Size | Rate | Audio |
| --- | ---: | --- | --- | --- |
| Studio logo reels | 2 | 1920x1080 | 531 @ 59.94, 558 @ 60 | 4 tracks each |
| Circuit previews | 16 | 352x256 | 600-625 @ 59.94 | 4 of 16 |
| Front-end mode icons | 19 | 250x250, 400x400, 400x320 | 60-80 @ 60 or 29.97 | none |

The two logo reels are `/data/fe/images/studioliverpool.bik` (`DATA02`, 531
frames, 8.8588 s) and `studioliverpool_fury.bik` (`DATA00`, 558 frames, 9.30 s),
which are the two files
[hd-frontend](hd-frontend.md#the-boot-chain-declared-and-then-watched)'s `Studio Logo` screen
names in its two skin families. **Which one a PS3 plays is still unknown**, for
the reason that page records: it depends on which of the six `skin.xml` copies
the runtime loads.

The 16 circuit previews are one per track, under
`/data/environments/<circuit>/fe/preview.bik` - ten seconds of footage each, at
a size that says they are meant for a panel in a menu rather than for the
screen. The four Zone circuits' previews are the only ones with sound.
**Played** (2026-11-19): Track Select's `FlyByMovie` panel draws the selected circuit's, looped and
stretched to 260x170 units; see `docs/ui/campaign-screens.md`, "The fly-by, drawn". Omega ships
none.

## What is in the logo reel

**The Studio Liverpool ident**, confirmed by decoding it on 2026-08-17: a
concentric blue disc resolving out of black, four craft assembling around it,
and a final card reading `STUDIO Liverpool` with the studio's mark. 531 frames
at 59.94 Hz.

This is worth stating because it closes a question rather than opening one.
`oag_hd::frontend::names::STUDIO_LOGO_MOVIE`'s doc comment recorded that the
file was "Bink, which nothing in this project decodes, so what is inside it is
unknown" and that **the name was the whole of the evidence**. It is not any
more: the name and the content agree. Confidence **94** - the cap on a claim
resting on static reading with no emulator capture behind it.

## Why `ffmpeg` and not a decoder in this workspace

[ADR-0024](../architecture/adr/0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md)
asks that this check be *made* rather than inherited from "video means
`ffmpeg`", because inheriting it by habit is the mistake that ADR was written
about. It was made on 2026-08-17:

- **Category 1, a pure-Rust library.** One candidate exists:
  `infinitier_bik_decoder` 0.0.14, which does target Bink 1 `BIKi`. It is
  **GPL-3.0-or-later** - the strong copyleft that ADR's licence bar names as the
  one kind that is not acceptable, because it would reach this project's own
  sources. `nihav` carries Bink decoders and is not published to crates.io at
  all. So the category is closed on licence, not on quality.
- **Category 2, our own decoder.** Closed by the rule. Bink is RAD's format, not
  Wipeout's; it is exactly the "published standard we did not invent" case, and
  a wrong Bink decoder fails the way a wrong MP3 decoder does - as
  plausible-looking noise rather than as an error.
- **Category 3, FFmpeg.** Which is where that ADR already puts the video path:
  linked in process since [ADR-0105](../architecture/adr/0105-movies-decode-in-process-as-they-play.md).

The **container header** is a different question from the codec and is read
here, exactly as [`.PMF`](pmf.md)'s and [`.IPF`](ipf.md)'s are. That is what
buys something a program stream cannot offer: a machine with no `ffmpeg` still
gets a correct frame count, size and rate off a `.bik`, so the sequencing stays
faithful and only the picture is missing.

## The pictures

`crates/game/src/movie/bink.rs`. `oag_video::bik::video_packets` cuts each frame
past its audio chunks, frame 0 always a keyframe and the last frame running to
the declared end of the file; `libavcodec`'s `bink` decoder takes the file's
first four bytes as its codec tag and the video flags word at `+0x24` as
extradata. `crates/game/tests/movie_ground_truth.rs` compares all 12,094
pictures of the 37 files with the `ffmpeg` executable reading the whole file:
identical.

The 1080p logo reel decodes at 786 frames a second on x86-64 and 587 on a
Galaxy S21, one thread ([atrac3plus.md](atrac3plus.md#video-decode-speed)).

## The audio is inside the video file

**Played, since 2026-09-21.** Six of the 37 files carry audio - count, rate,
channels, codec, all asserted on the disc - and `crate::movie::track`'s third
`MovieAudioKind`, `Container`, is what plays it. When the movie opens,
`oag_video::packets::bink_audio` copies the chosen track's packets
([below](#audio-packets)) out of the file, and
`crate::movie::container_audio::decode` decodes them from memory. Nothing is
written to disk and the file is not kept. The boot report on `just play hd`
reads:

```text
audio: 2 channel(s) at 48000 Hz, binkaudio_dct, track 0 of 4 (chosen, not measured), decoded to 8.88s
audio: Studio Logo's own track, 8.88 s, clocking the picture
```

where it used to read `audio: Studio Logo plays silently`.

**Track 0, and said so.** The two logo reels are the only files with more
than one track (four each), and this project has found no HD language/region
rule that picks among them - nothing has measured which of the four a PS3
actually plays. `MovieAudio::codec_clause` says `(chosen, not measured)`
whenever a file has more than one track, so that fact travels with the report
rather than reading as a measurement. [`ContainerTrack::seconds`] is also an
approximation for Bink specifically, and says so in its own doc: the header
carries no audio sample count at all, only a per-track sample rate and the
largest single decoded frame's byte size, so the *video* track's own measured
duration stands in until the audio is actually decoded - `MovieAudio::decode`
then reports the real one.

The reason it took this shape is structural rather than an omission. In a
`.PMF` the ATRAC3+ sits *beside* the video and `oag_game::movie::MovieAudio`
was originally shaped for only that: undecoded codec blocks plus an
`at3::Format`, decoded through `crate::at3`. Bink's audio sits *inside* the
same container the picture does, so playing it needed a third shape for
`MovieAudioKind` and its own route (`crate::movie::container_audio`)
rather than a new codec case down `crate::at3`'s existing one.

### What a movie holds for its sound

Measured 2026-11-29, release build, x86-64, load average 16 to 22, one process
per movie, MiB of resident memory above the process's start (`VmRSS` after the
open with the caller's blob dropped, `VmHWM` through the audio decode). Before
is the route that wrote `{key}.bik`/`{key}.mp4` beside a PCM cache and read it
back; after is the one above.

| Movie | File | Audio held | Held after open, before / after | Peak, before / after |
| --- | ---: | ---: | ---: | ---: |
| `studioliverpool_fury.bik`, HD's largest | 20.2 MiB | 197 KB | 41.3 / 42.4 | 67.7 / 62.3 |
| a Zone `preview.bik` | 4.3 MiB | 79 KB | 6.2 / 6.9 | 17.3 / 16.3 |
| 2048 `intro.mp4` (EU) | 45.1 MiB | 3.2 MB | 45.0 / 48.6 | 174.9 / 105.4 |
| 2048 `bb2048.mp4`, its largest, silent | 153.6 MiB | none | 155.8 / 157.0 | 309.0 / 310.3 |

A movie holds its picture packets either way (ADR-0105), which is why "held" is
close to the file's size; the audio adds its own bytes, not the file's.
`bb2048.mp4`'s 309 MiB peak is the picture path alone, unchanged here: the
packets are gathered while the caller's blob of the whole file is still alive.
`intro.mp4`'s peak falls because the decode no longer reads the file back and
`symphonia`'s MP4 reader no longer copies it.

**No PCM cache.** The Bink cache saved little: with it the first decode took 13
to 25 ms (read the copy, decode, write 1.7 to 1.9 MB of PCM) and a warm one 0.1
to 0.2 ms; without it every decode takes 5 to 7 ms, HD's largest reel included.
AAC never had one (58 to 76 ms for `intro.mp4`, before and after). Not measured
on the Steam Deck or a phone.

The PCM is unchanged: all nine audio tracks measured (HD's two logo reels and
four Zone previews, EU `intro.mp4`, USA `intro.mp4` and `introAS.mp4`) hash the
same through both routes.

The [ADR-0019](../architecture/adr/0019-atrac3plus-out-of-process.md)
consequence applies now that this is wired - a movie clocked by its own sound
is a playhead two consumers pace against rather than one - and
`oag_ui::frontend::Player`'s pacing against the reel's audio clock is exactly
that consumer.

[`ContainerTrack::seconds`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/game/src/movie/container_audio.rs

### Audio packets

Bink audio decodes in process through FFmpeg's `libavcodec`
([ADR-0101](../architecture/adr/0101-libavcodec-decodes-every-disc-codec-in-process.md),
[ADR-0106](../architecture/adr/0106-no-build-needs-the-ffmpeg-executable.md)). No
permissively licensed decoder exists to take or learn from (checked 2026-11-19),
and the [MultimediaWiki page](https://wiki.multimedia.cx/index.php/Bink_Audio)
leaves out how the coefficients are packed.

We cut the packets ourselves (`oag_video::bik::audio_packets`), as FFmpeg's
`bink` demuxer does: the offset table at `44 + 12 * tracks` has one entry per
frame plus the end, bit 0 a keyframe flag; each frame starts with one chunk per
audio track in header order, a `u32le` length then that many bytes, whose first
`u32` is the decoded length the decoder skips; a chunk shorter than 4 bytes is no
packet. The decoder's extradata is the file's first four bytes (`BIKi`), and the
codec is `binkaudio_dct` or `_rdft` by the track's flag.

`crates/music/tests/bink_audio_ground_truth.rs` decodes every audio track of every
`.bik` on the HD disc both ways: 6 files, 12 tracks, all DCT, stereo, 48 kHz,
identical sample for sample (x86-64 with NASM, 2026-11-28; confidence 98). Run
with `ffmpeg` off `PATH` and empty caches, HD's boot decodes the Studio Logo's
track 0 (894,720 samples of `StudioLiverpool_fury.bik`) in process; without
`ffmpeg` there is no picture and the intro is skipped, so it is heard only where
`ffmpeg` still draws the picture, until in-process video lands.

2048 and Omega: checked, differs. Neither ships a `.bik`: no path in any PSARC
of the Omega base and patch (`data00`..`data09`) or of the EU Vita base, patch and
DLC ends `.bik`, and neither extraction holds one loose (2026-11-28). 2048's
movies are `.mp4` ([mp4.md](mp4.md)).

## Playing one

```sh
# The reel the boot plays, in the boot that plays it.
just play hd

# Any of the 37, by path, capped so the first run is seconds rather than minutes.
just play hd --movie 'Data/FE/Images/StudioLiverpool_fury.bik' --movie-frames 300
just play hd --movie '/data/environments/talons_junction/fe/preview.bik'
```

`--movie` reaches a `.bik` by **path**, not by name hash: a PSARC stores real
paths and has no hash to address, so `boot::movies` branches on the container.
`hash:` addressing is a WAD-only spelling and means nothing here.

## See also

- [hd-status](hd-status.md) - the format-layer probe this continues
- [hd-frontend](hd-frontend.md) - the screen that names the reel, and what its chain is and is not evidence of
- [ADR-0025](../architecture/adr/0025-a-boot-chain-carries-its-provenance.md) - what let that chain be walked at all
- [pmf](pmf.md) and [ipf](ipf.md) - the other two containers through the same decode path
- [ADR-0105](../architecture/adr/0105-movies-decode-in-process-as-they-play.md) - movies decode in process as they play
- [ADR-0024](../architecture/adr/0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md) - the rule this page applies

[`oag_video::bik`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/video/src/bik.rs
