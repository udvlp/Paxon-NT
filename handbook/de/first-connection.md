Diese Seite zeigt einen vollständigen Ablauf: Verbindungsaufbau zu einem Digipeater, Befehl, Verbindungsabbau. Im Beispiel ruft
`DL1ABC` den Digipeater `DB0XYZ`.

## Voraussetzungen {#before}

- ein eigenes Rufzeichen unter **Extras › Einstellungen › Allgemein**,
- ein betriebsbereites Gerät unter **Extras › Einstellungen › Geräte**.

Das Antennensymbol rechts in der Menüzeile hat einen grünen Punkt, wenn alle Geräte bereit sind. Bei rotem Punkt nennt der
Tooltip das betroffene Gerät und die Ursache.

## Verbindungsaufbau {#connect}

1. Wähle in der Kanalleiste einen freien Kanal.
2. Wähle **Verbindung › Verbinden** oder **Verbinden** in der Befehlsleiste.
3. Trag unter **Station** das Rufzeichen ein: `DB0XYZ`.
4. Wähle unter **Eigenes Rufzeichen** Rufzeichen und SSID.
5. Wähle unter **Kanäle** den Funkkanal.
6. Klicke auf **OK**.

![Der Dialog »Verbinden« mit der Station DB0XYZ](scene:connect)

Paxon sendet `SABM`, die Statuszeile zeigt **Verbinde...**. Mit dem `UA` der Gegenstation steht die Verbindung:

```
DL1ABC: Verbunden mit DB0XYZ
```

::: tip
Digipeater für den Weg stehen hinter dem Ziel: `DB0XYZ DB0ABC` ruft `DB0XYZ` über `DB0ABC`, siehe
[Station und Weg](page:connecting#path).
:::

## Befehle an die Gegenstation {#command}

Eingaben gehen aus dem Eingabebereich unter der Konsole mit `Enter` hinaus. Der Befehlssatz hängt von der Software der
Gegenstation ab; bei den meisten Digipeatern liefert `h` eine Übersicht und `mh` die zuletzt gehörten Stationen.

![Verbunden mit DB0XYZ, der Befehl mh und seine Antwort](scene:main-connected)

Gesendeter Text steht rot in der Konsole, empfangener blau. Die zugehörigen Frames mit Quittungen und Wiederholungen zeigt der
[Monitor](page:monitor).

## Verbindungsabbau {#disconnect}

**Verbindung › Trennen** oder **Trennen** in der Befehlsleiste sendet `DISC`. Nach der Bestätigung meldet die Konsole:

```
DL1ABC: Getrennt von DB0XYZ
```

Die meisten Digipeater trennen auch auf den Befehl `q`. Der Text bleibt in der Konsole erhalten.

## Fehlersuche {#trouble}

»Verbindungsfehler« nach längerem **Verbinde...**
:   Auf keinen `SABM` kam eine Antwort; vorgegeben sind zehn Versuche. Prüfe Frequenz, Ablage, Datenrate, Rufzeichen mit SSID
    und die PTT.

Der Sender tastet, aber es kommt keine Antwort
:   Prüfe im Monitor, ob du die Gegenstation überhaupt dekodierst. Wenn ja, liegt es meist am Sendesignal: Übermodulation, zu
    kleiner Hub oder zu kurzer TXDELAY.

»Besetzt«
:   Die Gegenstation hat den `SABM` mit `DM` abgewiesen, etwa weil kein Kanal frei ist oder die SSID nicht bedient wird.

Unter **Kanäle** steht kein Funkkanal
:   Kein Gerät ist bereit. Ein Klick auf das Antennensymbol öffnet die Seite **Geräte**.

**UI-Ziel einstellen** öffnet sich statt **Verbinden**
:   In der Kanalleiste ist der Monitor gewählt. Wechsle auf einen freien Kanal.
