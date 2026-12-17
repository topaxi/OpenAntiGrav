# ADR-0122: A lobby may present a certificate authority's certificate

## Status

**Accepted** (2026-12-17). **Supersedes decision 3 of
[ADR-0070](0070-the-network-transport-is-webtransport.md)** (a certificate per run, pinned by
SHA-256) for a lobby that is given certificate files. ADR-0070 is not edited; its decision 3
still describes a lobby without them, a LAN host, a player who hosts a race and the race child.

## Context

A lobby minted a self-signed certificate at each start, so every restart gave a new hash that
had to reach every player again. A server with a host name of its own needs an identity that
survives a restart and a renewal. `docs/networking/server-roadmap.md` decision 6 chose a
certificate authority's certificate for a host name.

## Decision

1. **`oag-server lobby --cert-chain PEM --cert-key PEM`** presents the operator's certificate.
   Without the two flags nothing changes. Getting and renewing the certificate is the
   operator's job.
2. **The files are read again when they change**, looked at every 5 s (chosen) by modification
   time and length. Each new handshake is shown the newest certificate; open connections keep
   theirs, so no session or race is dropped. A pair that cannot be used (half written, key of
   another certificate, unreadable) keeps the one in use and is warned about once. Polling over
   a signal: a signal needs a renewal hook the operator has to remember and does not exist on
   Windows.
3. **A client chooses by what it was given.** A hash pins one certificate, as before. An empty
   certificate field (no `--lobby-hash`) asks for a certificate that a trusted authority issued
   for the dialled name. Verification is never switched off.
4. **The trusted authorities are Mozilla's roots, built into the client** (`webpki-root-certs`,
   already in the lock file; 112 roots, 119 KB of DER, CDLA-Permissive-2.0), on every native
   target, plus any extra root given (`--lobby-ca`, a private authority's PEM). The platform's
   store was not used: on Android `rustls-platform-verifier` needs a Kotlin component the APK
   does not package, and one list on every target is what the tests exercise. On Linux, the
   Steam Deck included, it loads the host's certificate files and fails when it finds none;
   whether a Steam runtime container shows it those files was not tried. A root added or
   distrusted by Mozilla reaches players with a dependency update and a release. A browser
   client, when one exists, leaves the check to the browser.
5. **A player-hosted room's offer is signed for the certificate the client was shown**, taken
   from its own TLS session; the lobby accepts the certificates it has served since it started
   (the newest four), so a renewal does not lock out people already connected.
6. **The race child keeps its own self-signed certificate**, and the lobby passes its hash on
   in the hand-off over the link the client has already verified.
7. **The key is read and never written, logged or quoted**: an error names the file and what is
   wrong with it. A key every user of the machine can read is warned about.

## Consequences

- A client built before this decision cannot join such a lobby without the hash, and the hash
  now changes at each renewal.
- A player behind a TLS-inspecting proxy with its own root is refused unless the root is given.
- Revocation is not checked: a leaked key is trusted until the certificate expires.
- A certificate that expires while the server runs is served until the files are renewed, and
  clients are refused with that reason.
- A player whose device clock is far wrong is refused, with a line that says to check it.
