# The console converter in a browser

A player opens one page, picks their own Pulse or Pure PSP disc image, and gets the data
folder the 3DS program reads. Nothing is uploaded: the disc is read from the picked file
with `FileReaderSync` in a Web Worker, and the files go to a folder the player picks or
into a ZIP the page builds.

The page is `ports/n3ds/web` (the converter library compiled to WebAssembly, plus
`site/`). It converts nothing itself: the library is the one the `convert` command line
runs (`ports/n3ds/packer`), so the two write the same files.

## Building

```sh
scripts/build-web-converter.sh release target/convert-3ds
scripts/build-web-converter.sh nightly target/convert-3ds
```

One page serves both channels: each has its own folder (`release/`, `nightly/`) with its
worker, module, FFmpeg build and `info.json` (build label and data format). The page offers
the release first, shows the data format of the one chosen, and marks a channel it does not
have as not available. It needs what `scripts/build-web.sh` needs, and the
`assets/mods/official` submodule (the converter applies the official mods' weapon numbers,
built into the module).

## What matches the command line

The same choice on the same disc gives the same files by name, and the same bytes for
everything but the converted sound (`music/*.adp`, `voice/*.adp`). The browser decodes with
FFmpeg's C paths compiled to WebAssembly and the command line with the machine's assembly,
so a few decoded samples differ before the ADPCM encoding. On a Pulse selection all 49 sound
files differ: 630,629 of 235,468,016 decoded samples (0.27 %), the largest by 4,187 of
32,768, the mean over all samples of those files 0.13.

The converter removes `version` before it writes anything and writes it last, so a folder
that was cancelled, or filled the card, is refused by the 3DS program.

## The races it loads

The converter learns which parts of the disc a race reads by loading races and recording the
reads (`oag_assets::record`); the recording becomes the folder's `disc/`. Loading every mode
by circuit by team by class was 4,352 loads on a Pulse disc, and 45 of them read anything no
earlier load had. On a Pure disc 22 of 3,200 did. A load that reads nothing new cannot change
the recording, so it loads:

- every mode and circuit, with the first team and class;
- every team over the first mode's circuits (Pure's Zone and Medievil teams read more on a
  second circuit, so one circuit is not enough);
- every class on the first circuit.

That is 349 reads on a whole Pulse disc where the full product took 4,373.

Both whole discs give the same files, byte for byte, as the full product did (command line,
Pulse EU and Pure EU). Other pressings are not compared. The later planning step races from
the recording and stops on a missing range ("holds no bytes at"), which caught a shorter rule
on Pure, but it does not try every combination.

## Time and memory

Measured on the workstation, headless Chromium, one circuit, one team and one class of Pulse
(206 MB of files):

| | time | peak memory |
| --- | --- | --- |
| Command line | 68 s | 196 MB |
| Browser, idle machine, folder or ZIP | 61 s | 852 MiB folder, 1,032 MiB ZIP |

A whole Pulse disc is 551 MB in 1,075 files. The command line takes 3 min 32 s (43 min 34 s
with the full product of loads, on a busier machine) with a 268 MB peak; a whole Pure disc,
315 MB, 1 min 57 s (10 min 50 s). Neither has been run in a browser.

The worker never returns to the browser while it converts, so file slices are not released
until it ends. It reads the disc in 1 MiB pieces and keeps the last 192 of them; without
that a whole-disc run passed 11 GiB in 20 minutes.

The progress bar weighs each stage's units by what one took when measured
(`ports/n3ds/packer/src/progress.rs`). One song is the longest step with nothing but the
clock and the bar's stripes moving: 2.5 s on an idle machine, 18 s on a loaded one.

## Test

```sh
node scripts/test-web-converter.mjs --site target/convert-3ds \
  --image data/images/pulse-psp-eu.chd --work target/web-converter-test --expect CLI_OUTDIR
```

It drives headless Chromium: converts to a folder (the browser's own file system stands in
for the card) and to a ZIP, compares both with the command line's folder, cancels a run,
fills the card, feeds it a file that is no disc, and checks that the bar only rises and
reaches 100 % with the result. `--shots DIR` writes screenshots at desktop and phone width.
It needs a disc image and is not part of `just`.
