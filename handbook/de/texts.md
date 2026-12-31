Unter **Extras › Einstellungen › Texte** stehen die Texte, die Paxon automatisch, auf Fernsteuerbefehle oder auf Tastendruck
sendet.

## Übersicht {#which}

| Text | Gesendet |
|---|---|
| **Begrüßung** | nach einem ankommenden Verbindungsaufbau |
| **Begrüßung (abwesend)** | an deren Stelle, solange weder ein Fenster noch Paxon Remote mit Paxon verbunden ist; leer: **Begrüßung** |
| **Abschied (//Q)** | auf `//quit` |
| **Info über die Station (//I)** | auf `//info`: üblich sind Standort, Gerät und Antenne |
| **Neuigkeiten (//NE)** | auf `//news` |
| »Textbaustein 1« bis »Textbaustein 10« | auf [Tastendruck](page:reading-writing#macros) |

Andere leere Texte werden nicht gesendet; auf `//info` und `//news` folgt dann ein entsprechender Hinweis.

Das Eingabefeld bricht lange Zeilen nur in der Anzeige um. Gesendet werden Zeilenenden und Leerzeilen, wie sie mit der Eingabetaste
gesetzt sind.

## Platzhalter {#placeholders}

`%n` steht für den Namen der Gegenstation aus der [Stationsdatenbank](page:stations), ersatzweise für ihr Rufzeichen, `%%` für ein
Prozentzeichen.

## Texte je Station {#per-station}

1. Wähle unter **Extras › Stationen** die Station und die Seite **Texte**.
2. Wähle den Text und gib die abweichende Fassung ein.
3. **Vorher Standardtext senden** bestimmt, ob der allgemeine Text vorangeht oder ersetzt wird.

## Umlaute und Länge {#style}

Texte gehen ohne andere Einstellung in Windows-1252 hinaus. Terminals mit einem anderen Zeichensatz zeigen Umlaute falsch an; für
sie sind `ae`, `oe` und `ue` die sichere Wahl.

Eine Bildschirmseite mit 2000 Zeichen belegt den Kanal bei 1200 Bit/s rund 15 Sekunden, ohne Quittungen und Wiederholungen.
Halte automatisch gesendete Texte entsprechend kurz.
