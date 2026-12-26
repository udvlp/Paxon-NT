The source callsign of an AX.25 frame is not authenticated. A PGP signature proves the origin and integrity of a text; the text itself
stays in plain. Paxon does not offer encryption, as it is not permitted in amateur radio.

## Setting up GnuPG {#prepare}

Paxon requires GnuPG 2:

- Linux: package `gnupg`, mostly installed already.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). Paxon looks for `gpg` in `Program Files\GnuPG\bin`, then on the path as on the other
  systems.

Create a key pair in Kleopatra (Gpg4win) or with `gpg --quick-gen-key DL1ABC`. The stations that are to check your signatures need the
public key.

## Signing texts {#sign}

1. Under **File › Send**, choose the protocol **Text**.
2. Go to the last step with **Next**.
3. Enable **Sign** and choose the key under **Private key**.
4. Click **Finish**. GnuPG asks for the passphrase itself.

## Checking signatures {#check}

Paxon checks signed texts on reception and writes the result to the console:

»The signature is valid.«
:   Text unchanged, signature matches the key.

»The signature is invalid, the message has been altered.«
:   The text was tampered with or altered on the way, by a character set conversion in a mailbox for example.

»Unknown« with an ID
:   The public key of the sender is missing.

**Show simplified results after checking signatures** under **Tools › Settings › Advanced** shortens the output.

## Public keys {#keys}

**Automatically add received public keys to keyring** on the same page adds received public keys to a keyring of its own; it is off by
default. Paxon does not accept secret keys.

::: warning
A key received over the air is no proof of identity. Compare the fingerprint with its owner through another channel.
:::
