Beim ersten Start fragt Paxon höchstens zwei Dinge. Danach trägst du dein Rufzeichen ein, und Paxon ist bereit für den
Anschluss ans Funkgerät.

## Die Sprache {#language}

Paxon nimmt die Sprache deines Systems, wenn sie Deutsch oder Englisch ist. Sonst öffnet sich eine Liste mit sieben
Sprachen: Wähl eine und klicke auf **OK**.

Ändern kannst du sie jederzeit unter **Extras › Sprache**; sie gilt sofort. Mit dem Häkchen
**Auch für Texte an Stationen** antwortet Paxon auch anderen Stationen in dieser Sprache, etwa auf
[Fernsteuerbefehle](page:remote-commands).

## Die Frage nach neuen Versionen {#consent}

Dann fragt Paxon, ob es nach neuen Versionen suchen darf. Sagst du ja, sieht es bei jedem Start und danach stündlich bei
GitHub nach. GitHub erfährt dabei deine IP-Adresse und die Version von Paxon, sonst nichts. Installiert wird nur, wenn du
noch einmal zustimmst.

Du kannst das später unter **Extras › Einstellungen › Erweitert** ändern. Mit nein geht Paxon nie von sich aus ins
Internet.

## Dein Rufzeichen {#callsign}

1. Wähle **Extras › Einstellungen**. Der Dialog beginnt mit der Seite **Allgemein**.
2. Klicke unter **Eigene Rufzeichen** auf **Hinzufügen**.
3. Trag bei **Rufzeichen** dein Rufzeichen ein, ohne Zusatz, also `DL1ABC`.
4. Setz bei **SSIDs** Häkchen vor die Zahlen, die du benutzen willst. Fürs Erste genügt `-0`.
5. Klicke auf **OK** und im Dialog der Einstellungen noch einmal auf **OK**.

![Das eigene Rufzeichen mit drei SSIDs](scene:own-callsign)

Jetzt bietet Paxon dein Rufzeichen beim Verbinden an, und andere können dich unter ihm anrufen.

## Was ist eine SSID? {#ssid}

Eine Zahl von 0 bis 15 hinter dem Rufzeichen. Sie unterscheidet mehrere Stationen desselben Funkers: `DL1ABC` zu Hause,
`DL1ABC-7` unterwegs. Die 0 schreibt man nicht mit; `DL1ABC` und `DL1ABC-0` sind dasselbe.

Mit mehreren SSIDs kannst du denselben Digipeater mehrmals zugleich erreichen, denn er unterscheidet die Verbindungen an
deinem Rufzeichen. Für den Anfang brauchst du das nicht. Benutzt du dein Rufzeichen schon in einem anderen Programm, zum
Beispiel für APRS, gib Paxon eine andere SSID.

## Weiter {#next}

Paxon kennt dich nun. Als Nächstes braucht es den Weg zum Funkgerät: [Welcher Anschluss?](page:choose-device)
