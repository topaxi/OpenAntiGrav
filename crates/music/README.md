# oag-music

A title's soundtrack: finding which archive entries hold music and decoding
ATRAC3+, ATRAC9, MP3 and Wwise media to PCM.

ATRAC3+ and Bink audio go through `oag-avcodec`, linked on every native target;
a build without it plays neither.

The half of the sound stack that has to know which title booted. `oag-sound` calls
it and holds the selection policy.

On the console targets (`psp`, `horizon`) `src/at9/decoder_absent.rs` stands in for
the ATRAC9 decoder: a stream is refused by name and no decoder is linked. No test on a
PC compiles it; `just check-consoles` does.
