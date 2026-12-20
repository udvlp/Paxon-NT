Paxon relay @VERSION@: `paxon-relay` lets a Paxon window or app reach a core behind NAT. Both
connect outward to the relay, which pairs them and passes their end-to-end encrypted bytes
through; it never sees plaintext and keeps nothing on disk. Paxon itself does not need it, and
the public relay `wss://relay.paxon.app` is preset in File › Remote access.

## Downloads

| Package | File |
| --- | --- |
| Linux x86_64 | [`paxon-relay-@VERSION@-linux-x86_64.tar.gz`](@DOWNLOAD@/paxon-relay-@VERSION@-linux-x86_64.tar.gz) |
| Linux aarch64 | [`paxon-relay-@VERSION@-linux-aarch64.tar.gz`](@DOWNLOAD@/paxon-relay-@VERSION@-linux-aarch64.tar.gz) |

Each archive holds the program, its systemd unit, `relay.toml` and `README.md` (the
installation behind a reverse proxy with TLS). [`SHA256SUMS.txt`](@DOWNLOAD@/SHA256SUMS.txt)
lists the checksums of both; `gh attestation verify <archive> --repo udvlp/Paxon-NT` shows that an
archive was built by the relay workflow from this tag.
