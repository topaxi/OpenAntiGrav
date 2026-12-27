# oag-mod

Mods: a folder, a `.zip` or a `.oagmod` read in place, the `oag-mod.toml`
manifest it carries, the search path, the built-in `oag-extras`, and a mod packed and
checked for sending over a LAN (`share`).

Knows no menu and no title; the crates that read a mod's files decide what they
mean. Format: [mods](../../docs/tools/mods.md) and
[ADR-0066](../../docs/architecture/adr/0066-the-menu-is-the-disc-plus-mods.md).

On the console targets (`psp`, `horizon`) `src/container_absent.rs` stands in for
`src/container.rs`: only the embedded mods are read, and no zip reader is linked.
No test on a PC compiles it; `just check-consoles` does.
