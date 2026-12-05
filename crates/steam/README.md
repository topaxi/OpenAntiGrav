# oag-steam

Puts a title in a player's Steam library as a non-Steam game: finds the Steam
install and its accounts, reads and writes the binary `shortcuts.vdf`, refuses
to touch it while Steam runs, and places a shortcut's artwork in the account's
`grid` folder. User guide: `docs/tools/steam.md`.

It is a leaf beside `oag-io` (its only dependency) and knows no title, disc or
renderer: callers hand it strings and PNG bytes. `oag-game` is the one caller.
