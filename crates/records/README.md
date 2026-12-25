# oag-records

What a race leaves behind and the file that keeps it (`records.toml`): best lap
and total per circuit, mode and class, campaign medals, loyalty, XP, lifetime
counters. One code for the desktop and the console ports, so their files agree.

Text in, text out: finding, reading and writing the file is the caller's. Depends
on the `Title` type, never on a title package, and on no renderer, mixer, input,
window or race crate (`oag-raceplay` reads a race into its `Observation`;
`oag-game` owns the desktop's file).
