Das Absenderrufzeichen eines AX.25-Frames ist nicht authentifiziert. Eine PGP-Signatur weist Urheber und Unversehrtheit eines
Textes nach; der Text selbst bleibt im Klartext. Verschlüsselung bietet Paxon nicht an, da sie im Amateurfunk nicht zulässig ist.

## GnuPG einrichten {#prepare}

Paxon benötigt GnuPG 2:

- Linux: Paket `gnupg`, meist bereits installiert.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). Paxon sucht `gpg` in `Program Files\GnuPG\bin`, dann wie auf den anderen Systemen im
  Suchpfad.

Ein Schlüsselpaar erzeugst du in Kleopatra (Gpg4win) oder mit `gpg --quick-gen-key DL1ABC`. Den öffentlichen Schlüssel benötigen
die Stationen, die deine Signaturen prüfen sollen.

## Texte signieren {#sign}

1. Wähle unter **Datei › Senden** das Protokoll **Text**.
2. Geh mit **Weiter** zum letzten Schritt.
3. Aktiviere **Signieren** und wähle unter **Privater Schlüssel** den Schlüssel.
4. Klicke auf **Fertigstellen**. Die Passphrase fragt GnuPG selbst ab.

## Signaturen prüfen {#check}

Signierte Texte prüft Paxon beim Empfang und schreibt das Ergebnis in die Konsole:

»Die Unterschrift ist gültig.«
:   Text unverändert, Signatur passt zum Schlüssel.

»Die Unterschrift ist ungültig, die Nachricht wurde verändert.«
:   Der Text wurde manipuliert oder unterwegs verändert, etwa durch eine Umwandlung des Zeichensatzes in einer Mailbox.

»Unbekannt« mit einer Kennung
:   Der öffentliche Schlüssel des Absenders fehlt.

**Vereinfachte Ergebnisse von Signatur- prüfungen anzeigen** unter **Extras › Einstellungen › Erweitert** kürzt die Ausgabe.

## Öffentliche Schlüssel {#keys}

**Öffentliche Schlüssel automatisch zum Schlüsselring hinzufügen** auf derselben Seite übernimmt empfangene öffentliche Schlüssel
in einen eigenen Schlüsselring; vorgegeben ist das aus. Geheime Schlüssel nimmt Paxon nicht an.

::: warning
Ein über Funk empfangener Schlüssel ist noch kein Nachweis der Identität. Vergleiche den Fingerabdruck mit dem Inhaber auf einem
anderen Weg.
:::
