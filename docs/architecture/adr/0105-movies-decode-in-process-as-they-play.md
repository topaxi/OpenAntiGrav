# ADR-0105: Movies decode in process as they play; no transcode, no movie cache

## Status

Accepted (2026-11-29). Supersedes [ADR-0008](0008-av1-movie-cache.md) (the lossless AV1
movie cache) and [ADR-0017](0017-gstreamer-native-video.md) (GStreamer for H.264 on Linux),
and through ADR-0017 what was left of [ADR-0016](0016-platform-native-h264-decode.md). It is
[ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md)'s decision 8, built.
ADR-0019's movie clock rule stands: a movie with sound is paced by its audio.

## Context

Every movie went through `ffmpeg` once, into lossless AV1 under the cache, and was decoded
from there by `re_rav1d`; on Linux a GStreamer build could decode `.PMF` H.264 instead. A
first boot paid the transcode (Pulse PSP 80 s, 2048 409 s), a machine without `ffmpeg` had
no picture, and Android has no `ffmpeg` at all. ADR-0101 linked `libavcodec` for the audio
codecs and named video as the next step, after two measurements: real-time decode on a
phone, and the decoders' size.

**Real time** (`crates/avcodec/examples/decode_movie.rs`, a whole movie, one thread,
2026-11-29; `docs/formats/atrac3plus.md`, "Video decode speed"): the slowest movie, 2048's
960x544 `intro.mp4`, decodes at 386 frames a second on a Galaxy S21 (13 times its rate),
HD's 1080p logo reel at 587 (10 times), and no single picture took longer than 6.9 ms, against
a four-frame ring of 67 ms at 60 Hz. Frame threading is not needed.

**Pictures**: every movie of every disc, 37 HD Bink files, 26 and 27 2048 `.mp4`, 23 Pulse
and 15 to 17 Pure `.PMF` per pressing, the PS2's two `.PSS` and two `.IPF`, 111,961 pictures
in all, decode in process byte-identical to the `ffmpeg` executable, MPEG-2 and IPU included
(`crates/game/tests/movie_ground_truth.rs`).

## Decision

1. **`libavcodec` decodes every movie's pictures in process, a packet at a time as it
   plays**, on the targets ADR-0101 links it on (every native target: Linux,
   Android, iOS, macOS, Windows with MinGW and MSVC).
   The decoders are `h264`, `mpeg2video`, `ipu` and `bink`, always built. No file is written
   for a picture and nothing is decoded ahead of the four-frame ring
   ([ADR-0010](0010-movie-decode-thread.md)).
2. **Our demuxers cut the packets**, the way FFmpeg's demuxers and parsers cut them
   (`oag_video::packets`): a `.PMF`'s access units, a `.PSS`'s pictures off its demuxed video
   stream (`oag_video::mpeg2`, which also reads the size, rate and count `ffprobe` used to),
   an `.IPF`'s slots, a Bink file's frames past their audio chunks, an `.mp4`'s samples with
   its `avcC`. `libavformat` stays unbuilt.
3. **A movie `libavcodec` refuses** (every native target links it since
   2026-11-29; the web has neither), **the `ffmpeg` executable decodes into a pipe** as the movie plays (`movie::child`): raw
   `yuv420p` pictures, `-fps_mode passthrough`, read in order, restarted on a rewind. Its
   input is the movie's own bytes written under the movie directory (a `.PMF`'s elementary
   stream, an `.IPF` in `ffmpeg`'s `ipum` wrapper). No transcode.
4. **Removed**: the AV1 transcode and its cache files, `oag_video::av1` and `ivf`,
   `re_rav1d` and `oag-video`'s `av1` feature, the GStreamer `native-video` feature,
   `--refresh-video` and `--prefer-av1-cache`, the movie half of `--prefetch` (it converts
   sounds only) and the loading screen's transcode counter.
5. **The web is unchanged**: the browser's WebCodecs decodes a `.PMF`, and the rest have no
   picture there. A later change links `libavcodec` into the web build.

## Consequences

- **A first boot no longer waits for movies.** Cold start with an empty cache, debug build,
  `--screenshot --ticks 30`: Pulse PSP EU 80.49 s to 0.22 s, HD/Fury 50.16 s to 0.41 s, Pulse
  PS2 68.02 s to 0.32 s. A warm start was 0.44 s to 1.09 s before.
- **No movie needs `ffmpeg`** on the linked targets, Android included; the
  executable remains the fallback for a movie `libavcodec` refuses, so the
  download offer still has a purpose everywhere.
- **The movie directory still exists**: a container-hosted audio track (Bink, 2048's AAC) is
  decoded from a copy of the movie there, and the `ffmpeg` pipe reads its input from there.
- **A fault inside FFmpeg on bad input takes the game with it**, as ADR-0101 already says
  for audio.
- **Size**: the four picture decoders are what a stripped build gains, against `re_rav1d`
  and GStreamer leaving (`docs/formats/atrac3plus.md`, "Sizes").
- **A movie decodes on its feed's worker thread**, one decoder per movie, single-threaded;
  rewinding a looping movie is a flush and a restart from its first packet.
