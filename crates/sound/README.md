# oag-sound

What the game plays: soundtrack selection and playlists, effect banks and cues,
and HD's authored mix, over the `oag-audio` mixer.

Has no normal dependency on a title package or on `oag-game`: the host supplies a library for
opening sources and, each tick, plain data describing the race.

After a change to the cues or to `oag-raceplay`'s `view`, run `scripts/check-cue-parity.sh`: a
race without a view must raise the same cues as one with it.
