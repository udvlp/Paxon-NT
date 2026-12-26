Auf Funk kann jeder unter jedem Rufzeichen senden. Mit PGP unterschreibst du einen Text so, dass die Gegenseite prüfen kann,
ob er wirklich von dir stammt und unverändert ist. Lesbar bleibt er für alle: Verschlüsseln ist im Amateurfunk nicht
erlaubt, und Paxon bietet es nicht an.

## Vorbereiten {#prepare}

Paxon benutzt dafür das freie Programm GnuPG 2:

- Windows: installiere [Gpg4win](https://www.gpg4win.org/).
- macOS: `brew install gnupg`.
- Linux: das Paket `gnupg` ist meist schon da.

Hast du noch keinen Schlüssel, leg einen an, in Kleopatra von Gpg4win oder im Terminal mit `gpg --quick-gen-key DL1ABC`. Dabei
entsteht ein geheimer Schlüssel, der bei dir bleibt, und ein öffentlicher, den andere zum Prüfen brauchen.

## Einen Text unterschreiben {#sign}

1. Wähle **Datei › Senden**, dann **Text** als Protokoll.
2. Geh mit **Weiter** bis zum letzten Schritt.
3. Kreuz **Signieren** an und wähle deinen Schlüssel unter **Privater Schlüssel**.
4. Klicke auf **Fertigstellen**. GnuPG fragt in einem eigenen Fenster nach der Passphrase.

## Unterschriften prüfen {#check}

Kommt ein unterschriebener Text an, prüft Paxon ihn von selbst und schreibt das Ergebnis in die Konsole:

»Die Unterschrift ist gültig.«
:   Text und Absender stimmen.

»Die Unterschrift ist ungültig, die Nachricht wurde verändert.«
:   Trau dem Text nicht. Es kann auch ein Zeichen auf dem Weg verloren gegangen sein; lass ihn noch einmal senden.

»Unbekannt« mit einer Kennung
:   Dir fehlt der öffentliche Schlüssel des Absenders.

Mit **Vereinfachte Ergebnisse von Signatur- prüfungen anzeigen** unter **Extras › Einstellungen › Erweitert** beschränkt sich
Paxon auf das Wesentliche.

## Schlüssel anderer {#keys}

Öffentliche Schlüssel werden oft in Mailboxen verteilt. Mit
**Öffentliche Schlüssel automatisch zum Schlüsselring hinzufügen** auf derselben Seite sammelt Paxon jeden, der dir begegnet,
in einem eigenen Schlüsselring. Ab Werk ist das aus. Geheime Schlüssel nimmt Paxon nie an.

::: warning
Ein gesammelter Schlüssel beweist nicht, wem er gehört. Vergleich seinen Fingerabdruck mit dem Besitzer, am besten im
Gespräch.
:::
