# oag-site

The website's background: `oag-trackfile`'s generated figure-eight, raced by three
craft on a ship this project authors, drawn as single-colour wire. Nothing is read
from a disc.

A composition root of its own, beside `oag-game`: it links the simulation half of
`oag-raceplay` (no `view` feature) and draws with a line pass of its own, not
`oag-render`, whose race view needs a disc. Built for the browser as a `cdylib`
(`wasm-bindgen`), and natively as `oag-site` for headless screenshots.
