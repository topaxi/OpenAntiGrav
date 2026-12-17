# oag-portmap

Asks the default gateway to forward one UDP port to this machine, for a player who hosts an
online race: PCP, NAT-PMP and UPnP IGD, renewed while the `Mapping` is held and removed when it
is dropped. Nothing else is ever asked of the router.

A leaf: it knows no game and depends on no workspace crate. Only `oag-game` uses it, so
`oag-server` never carries it. The web build has no sockets and gets an empty crate.
See [online lobby](../../docs/networking/online-lobby.md), "The router port".
