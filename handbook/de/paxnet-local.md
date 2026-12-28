Eine Station ohne eigenes Netzprotokoll, etwa eine Mailbox, wird als lokaler Nachbar eingetragen. PaxNet meldet sie im Netz und reicht Connects
an sie weiter.

![Connects zu DB0XYZ und zur Mailbox DB0XYZ-8](drawing:paxnet-mailbox)

## Mailbox mit eigenem Rufzeichen {#own-call}

Die Zeile auf der Seite **Nachbarn** nennt Port, Rufzeichen und `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Benutzer erreichen die Mailbox am Prompt mit `C DB0MBX-8`. FlexNet-Nachbarn erhalten sie als Ziel mit Kosten 20. Belegt sie mehrere SSIDs,
steht die höchste dahinter: `1 DB0MBX-8 LOCAL 9` umfasst 8 und 9.

## Mailbox unter einer SSID des Knotens {#own-ssid}

Eine Mailbox kann auch eine SSID aus dem Bereich von PaxNet erhalten:

```
1 DB0XYZ-8 LOCAL
```

- Connects zu DB0XYZ-8 gehen aus dem ganzen Netz an die Mailbox, am Prompt genügt `C -8`.
- Antwortet sie 20 Sekunden lang nicht oder lehnt sie ab, übernimmt PaxNet den Anrufer am Prompt. Drei Minuten lang gehen weitere Anrufer direkt
  dorthin, es sei denn, die Mailbox ist wieder zu hören.
- Die Nachbarn erhalten kein zusätzliches Ziel, da die SSID bereits zum Knoten gehört.
- Mindestens eine SSID muss PaxNet selbst behalten.

## Zeichen von FlexNet {#signs}

::: since 4.0.4062
Statt `LOCAL` genügen am Ende der Zeile die Zeichen von FlexNet, eine höchste SSID steht davor: `1 DB0MBX-8 9 $`. Eine Laufzeit misst PaxNet
in keinem dieser Fälle.

| Zeile | Wirkung |
|---|---|
| `1 DB0MBX-8 $` | wie `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | ebenso, aber nur der Sysop sieht die Station in `LINKS`, `DESTINATIONS` und `FIND` |

Eine Station mit `#`, etwa ein Service-Terminal, erreicht weiterhin jeder, der ihr Rufzeichen kennt. Den Nachbarn wird sie gemeldet; mit
`1 DB0ABC-9 LOCAL )` entfällt auch das.
:::

## Strecke zur Mailbox {#link}

| Mailbox | Strecke |
|---|---|
| auf einem anderen Rechner | AXUDP |
| auf demselben Rechner | AXUDP über `127.0.0.1` mit zwei verschiedenen UDP-Ports |
| hinter einem TNC | KISS oder 6PACK an einer seriellen Schnittstelle |

Entferne auf dieser Strecke **Benutzer dürfen verbinden** nicht, wenn die Mailbox selbst Connects durch PaxNet aufbaut, zum Beispiel
für Store and Forward. Sie gilt dem Knoten als Benutzer.

## Terminal des Betreibers {#terminal}

Die eigenen Rufzeichen von Paxon sind über den Kanal »PaxNet« erreichbar: Ein Benutzer connectet am Prompt `C DL1ABC`, der Connect erscheint
im Terminal. Ein Eintrag ist dafür nicht nötig.

## Fehlersuche {#trouble}

Statt der Mailbox antwortet der Prompt
:   Die Mailbox hat den Connect nicht angenommen. Prüfe die Strecke mit einem Connect vom Terminal aus und die Portnummer in der Zeile.

Die Mailbox kann nicht über PaxNet verbinden
:   Dem Kanal fehlt **Benutzer dürfen verbinden**, oder **Verbindungen je Station** ist zu niedrig.
