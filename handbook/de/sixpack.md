6PACK überträgt neben den Frames auch DCD und Sendezustand des TNC in Echtzeit. Den Kanalzugriff steuert deshalb Paxon, und bis zu
sieben TNCs lassen sich im Ring an einer seriellen Schnittstelle betreiben. Paxon verhält sich dabei wie der FlexNet-Treiber
`6pack.dll`.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit dem EPROM `6pack.bin` der FlexNet-Gruppe |
| TNC3S | mit 6PACK-Firmware; die beiden Modems sind zwei Geräte in Paxon. In dieser Form erprobt. |
| Quansheng UV-K5 V3 | mit 6PACK-Firmware; mit [`PR430`](page:pr430#uv-k5) steuert Paxon zusätzlich die Frequenz |

Für den PR430 gibt es eine [eigene Geräteart](page:pr430).

## Voraussetzungen {#needs}

- ein oder mehrere TNCs mit 6PACK-Firmware,
- serielle Schnittstelle oder USB-Adapter,
- gleiche Baudrate bei allen TNCs.

Ein einzelner TNC wird wie üblich angeschlossen. Im *Ring* führt TXD des Rechners zu RXD des ersten TNC, dessen TXD zum nächsten und
der letzte zurück zum Rechner; Einzelheiten nennt das Handbuch der TNCs.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `6PACK`.
2. Wähle **Schnittstelle** und **Baudrate**.
3. Trag die **TNC-Nummer** ein: 0 für den ersten oder einzigen TNC.
4. Klicke auf **OK**.
5. Leg für jeden weiteren TNC ein Gerät mit derselben Schnittstelle und Baudrate und der nächsten Nummer an.
6. Klicke auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **TNC-Nummer** | Position im Ring, 0 bis 6 |
| **TXDELAY** | Vorlauf nach dem Tasten in Einheiten von 10 ms; 15 sind 150 ms |
| **Persistenz**, **Slottime** | Kanalzugriff nach p-Persistenz, üblich 63 und 10 (100 ms) |
| **Vollduplex** | sendet ohne Rücksicht auf die DCD; nur bei getrennter Sende- und Empfangsfrequenz |

## Kalibrieren {#calibrate}

**Kalibrieren** unter **Extras › Einstellungen › Geräte** lässt den TNC zum Einstellen des Hubs ein Testsignal senden: vier
Aussendungen von je rund 15 Sekunden innerhalb einer Minute, vorzeitig beendet mit **Stoppen**.

::: tip
Verwende dabei eine Kunstantenne oder eine freie Frequenz.
:::

## Prüfen {#check}

Anders als bei KISS melden sich die TNCs bei der Initialisierung. Der Status **Bereit** bestätigt daher auch, dass der TNC
antwortet.

## Fehlersuche {#trouble}

»TNC antwortet nicht«
:   Prüfe Versorgung, Verkabelung, Baudrate und Firmware. Im Ring unterbricht ein einziger ausgefallener TNC die Kommunikation mit
    allen.

»… von einem anderen Gerät mit anderen Einstellungen belegt«
:   Geräte an derselben Schnittstelle haben verschiedene Baudraten oder unterschiedlichen RTS/CTS-Handshake.

Empfang funktioniert, der Sender wird nicht getastet
:   Der TNC meldet dauernd DCD. Bei Modems mit einfacher Trägererkennung muss die Rauschsperre geschlossen sein.
