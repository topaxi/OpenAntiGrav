# The lobby's certificate

A client has to know it reached the lobby it asked for. There are two ways, and the lobby's
command line picks
([ADR-0122](../architecture/adr/0122-a-lobby-may-present-a-certificate-authoritys-certificate.md)):

| Lobby started | Certificate | What a player enters |
| --- | --- | --- |
| plain | self-signed, new at each start, its SHA-256 printed | the address and the 64 digits |
| `--cert-chain`, `--cert-key` | the operator's, from a certificate authority | the address alone |

The race child, a LAN host and a player who hosts a race always use a self-signed certificate
whose hash travels over a link already checked.

## For the operator

```sh
oag-server lobby --image <source> \
  --cert-chain /etc/oag/fullchain.pem --cert-key /etc/oag/privkey.pem
```

- `--cert-chain`: PEM, the server's own certificate first, then every intermediate (an ACME
  client's `fullchain.pem`). The certificate must name the host people type. Without the
  intermediates clients refuse it as untrusted.
- `--cert-key`: PEM private key of the first certificate (PKCS#8, PKCS#1 or SEC1). RSA, ECDSA
  P-256, P-384 and P-521 and Ed25519 keys load.
- Both files must be readable by the server's user and, for the key, by nobody else; a key
  every user can read is warned about at each load. The server writes neither file.
- Getting and renewing the certificate is left to your ACME client or authority. No restart or
  signal is needed: the files are looked at every 5 s and a changed pair is used for new
  connections. The log says `serving a new certificate`; a pair that cannot be used says
  `keeping the certificate in use` and why, once. Point at the files the client rewrites (a
  symlink is followed).
- Expiry is not checked at load. An expired certificate is served and every player is told it
  has expired.
- `--hash-out` and the `lobby cert-hash` line still name the certificate served at start.

## For the player

The default lobby is always checked by name. For another one, leave **LOBBY CERTIFICATE** empty
(on the command line, give no `--lobby-hash`) and the
certificate is checked against the address's name and Mozilla's root list. `--lobby-ca PEM`
adds a private authority's root. A refusal comes back from the handshake, in the player's
language:

| Reason | Meaning |
| --- | --- |
| The certificate is for another name | the address typed is not one the certificate names |
| The server's certificate has expired | the operator has not renewed it |
| Certificate not valid yet: check your clock | most often the player's device clock |
| The certificate has no trusted issuer | self-signed, or a private or unknown authority |
| The certificate does not match the hash | the 64 digits are for another certificate |
| The server's certificate was refused | anything else wrong with it |

## Evidence

`cargo nextest run -p oag-net certificate::` makes its own authority and covers joining by
name, a restart and a renewal under one client configuration, a pre-renewal session hosting a
room, a half-written pair and each refusal. `net_ground_truth`'s
`the_lobby_forks_real_races_and_the_clients_reconnect_to_them_and_come_back` runs the real
`oag-server lobby` on certificate files and renews them under it (needs a disc image).

On 2026-12-17 two `oag-game --online localhost:PORT --lobby-ca root.pem` clients raced through
a real lobby on an RSA-2048 certificate from an `openssl` authority, with no bad state hash,
and the menus showed the untrusted-issuer and hash refusals. The same pair also raced a room
one of them hosted (`--online-host`), its offer signed for the authority's certificate; no
automated test covers that step in the game. No public authority's certificate
and no remote host was tried.
