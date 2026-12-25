# oag-ui-screens

The front end's individual screens, built on `oag-ui`: the campaign map, the
end-of-race screens, the pickers, the name-entry and confirm prompts, the track
panel and the LICENCES screen. `shell` reads the front end they draw from out of the disc, for the
desktop and for a port (`docs/architecture/menus.md`, "What a port loads").

A drawing crate, not a gameplay one. `oag-ui` holds the core and must not depend on
this crate.
