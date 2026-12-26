On the air anybody can transmit under any callsign. With PGP you sign a text so that the other side can check whether it is
really from you and unchanged. It stays readable for everybody: encryption is not allowed in amateur radio, and Paxon does
not offer it.

## Preparing {#prepare}

Paxon uses the free program GnuPG 2 for it:

- Windows: install [Gpg4win](https://www.gpg4win.org/).
- macOS: `brew install gnupg`.
- Linux: the package `gnupg` is mostly there already.

If you have no key yet, make one, in Kleopatra of Gpg4win or in a terminal with `gpg --quick-gen-key DL1ABC`. That makes a
secret key, which stays with you, and a public one, which others need for checking.

## Signing a text {#sign}

1. Choose **File › Send**, then **Text** as the protocol.
2. Go to the last step with **Next**.
3. Tick **Sign** and choose your key under **Private key**.
4. Click **Finish**. GnuPG asks for the passphrase in a window of its own.

## Checking signatures {#check}

When a signed text arrives, Paxon checks it by itself and writes the result into the console:

“The signature is valid.”
:   Text and sender are right.

“The signature is invalid, the message has been altered.”
:   Do not trust the text. A character may also have been lost on the way; have it sent again.

“Unknown” with an ID
:   You do not have the public key of the sender.

With **Show simplified results after checking signatures** under **Tools › Settings › Advanced** Paxon keeps to the essentials.

## Keys of others {#keys}

Public keys are often distributed in mailboxes. With **Automatically add received public keys to keyring** on the same page
Paxon collects every one you come across in a keyring of its own. At first that is off. Paxon never takes secret keys.

::: warning
A collected key does not prove whom it belongs to. Compare its fingerprint with the owner, best in person.
:::
