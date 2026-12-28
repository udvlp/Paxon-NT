Paxon führt eine Liste aller gehörten Stationen und rekonstruiert aus den Frames auf dem Kanal den Text fremder Verbindungen.

## Gehörte Stationen {#heard}

`F12` zeigt die Liste unter dem Monitor, die zuletzt gehörte Station zuerst:

![Die Liste der gehörten Stationen](scene:heard)

| Spalte | Bedeutung |
|---|---|
| **Zuletzt gehört** | Uhrzeit, bei älteren Einträgen mit Datum |
| **Kanal** | Funkkanal |
| **Weg** | **direkt** oder die durchlaufenen Digipeater |
| **Frames** | Zahl der empfangenen Frames |
| **Signal** | Pegel und Güte des letzten Frames, beim Soundmodem und bei AXUDP Version 2 (dort vom entfernten Empfänger) |

Ein Doppelklick öffnet **Verbinden** mit Rufzeichen, umgekehrtem Digipeaterpfad und Funkkanal. Die Verbindung belegt den nächsten
freien Kanal.

**direkt** besagt nur, dass du die Station ohne Digipeater empfängst; der umgekehrte Weg kann schlechter sein.

## Verbindungen mitlesen {#follow}

**Ansicht › Verbindung mitlesen** setzt den Text beider Richtungen in der richtigen Reihenfolge zusammen und entfernt
Wiederholungen:

![DL2ABC-7 liest in der Mailbox DB0ABC](scene:follow)

Das Fenster zeigt zunächst die jüngste Verbindung, einschließlich der bereits empfangenen Frames; andere stehen unter
**Verbindung** zur Wahl. Nicht empfangene Frames sind mit »hier fehlen Frames« gekennzeichnet.

Aus dem Monitor öffnet **Verbindung mitlesen** im Kontextmenü eines Frames das Fenster für dessen Verbindung.

::: tip
AX.25 überträgt unverschlüsselt. Auch deine Verbindungen kann jede Station in Reichweite auf diese Weise mitlesen.
:::

## Ping {#ping}

::: since 4.0.4065
Der Ping sendet fünf TEST-Frames nacheinander an eine Station, ohne Verbindung. Die Gegenstelle sendet jeden zurück (AX.25 2.2):

1. Wähle **Extras › Ping** oder in der Liste der gehörten Stationen im Kontextmenü einer Station **Ping**.
2. Prüfe **Station und Weg** (Digipeater nach dem Rufzeichen), **Eigenes Rufzeichen** und **Kanal**.
3. Klicke auf **Starten**.

![Ping an DB0ABC: ein Frame blieb ohne Antwort](scene:ping)

Die **Laufzeit** zählt von der Übergabe des Frames an das Gerät bis zur Antwort, also einschließlich des Wartens auf den freien Kanal und
beider Aussendungen. Kommt nach dem Aussenden 10 Sekunden lang nichts, je Digipeater 10 Sekunden länger, gilt der Frame als nicht
beantwortet, und der nächste folgt.

Stationen vor AX.25 2.2 kennen `TEST` oft nicht und schweigen. Keine Antwort heißt deshalb nicht, dass die Strecke gestört ist.
Hostmode-TNCs und PC/FlexNet stehen nicht zur Wahl: Bei ihnen bildet das Gerät die Frames.
:::
