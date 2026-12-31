Ein Nachbar ist ein anderer Knoten, mit dem PaxNet eine ständige Verbindung hält und Ziele austauscht. Beide Betreiber tragen den Link ein.

![Vier Knoten mit FlexNet und NET/ROM, und was DB0XYZ davon kennt](drawing:paxnet-net)

## Nachbarn eintragen {#add}

1. Richte die Strecke als Gerät ein, zum Beispiel [AXUDP](page:axudp).
2. Lies unter **Extras › PaxNet**, Seite **Kanäle**, die Portnummer des Kanals ab.
3. Trag auf der Seite **Nachbarn** je Nachbar eine Zeile ein.
4. Entferne auf reinen Linkstrecken das Häkchen bei **Benutzer dürfen verbinden**. Der Nachbar und alles, was über ihn kommt, bleibt
   zugelassen.

![Drei Nachbarn: FlexNet, NET/ROM und eine Mailbox](scene:paxnet-neighbours)

Aufbau einer Zeile: `Port Rufzeichen [Digipeater] [Art] [Zahl] [Zeichen]`

| Zeile | Nachbar |
|---|---|
| `2 DB0ABC` | FlexNet auf Port 2 |
| `1 DB0ABC DB0DIG` | FlexNet auf Port 1 über den Digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM mit Qualität 192 |
| `3 DB0NET INP3` | NET/ROM mit INP3 |
| `1 DB0MBX-8 LOCAL` | Station ohne Netzprotokoll, siehe [Mailbox am Knoten](page:paxnet-local) |

## FlexNet {#flexnet}

Kosten sind Laufzeiten in 1/10 s. PaxNet misst jeden Link laufend und wählt den Weg mit der kleinsten Summe. Ein Zeichen am Ende der
Zeile schränkt ein, was gemeldet wird:

| Zeichen | Wirkung |
|---|---|
| `-` | Nachbar selbst wird nicht weitergemeldet |
| `!` | Ziele des Nachbarn werden nicht weitergemeldet |
| `>` | beides |
| `)` | beides, und Benutzer sehen den Nachbarn nicht |
| `+` | Kosten um 2000 erhöht, nur Ausweichweg |
| `=` | Ziele des Nachbarn werden nicht weitergemeldet, er selbst erhält keine Ziele |
| `<` | der Nachbar erhält keine Ziele |

::: since 4.0.4070
Fällt ein Weg aus oder wird er schlechter, nimmt PaxNet sofort einen anderen, wenn dessen Kosten zeigen, dass er nicht über PaxNet selbst
zurückführt. Sonst nimmt es das Ziel zurück und wartet, bis die Nachbarn davon wissen: 30 s und zwei Laufzeiten des langsamsten Links,
höchstens 5 Minuten, solange die gemeldeten Kosten noch steigen. So lange fehlt das Ziel in der Liste.

Ein Link, der in einer Stunde mehr als dreimal ausfällt, kostet für jeden weiteren
Ausfall 20 mehr, bis der Ausfall eine Stunde zurückliegt. Muss PaxNet Frames wiederholen, steigen die Kosten mit deren Anteil: Geht jeder
zweite Frame doppelt hinaus, zählt die eigene Laufzeit anderthalbfach, höchstens vierfach. Wird ein Link plötzlich langsamer, steigen seine
Kosten nach drei Messungen.

Führt ein Verbindungswunsch über andere Knoten zu PaxNet zurück oder fällt der Link während des Aufbaus aus, versucht PaxNet es einmal
über einen anderen Weg. Gibt es keinen, erhält der Anrufer sofort eine Absage. Antwortet die gerufene Station nicht oder lehnt sie ab,
bleibt es bei einem Versuch.
:::

Mit **FlexNet-Nachbarn selbst finden** auf der Seite **Kanäle** rufen sich Knoten auf einem gemeinsamen Kanal mit UI-Frames an `FLXNET` und
bauen den Link ohne Eintrag auf. Das eignet sich für Kanäle, auf denen nur bekannte Knoten arbeiten.

::: since 4.0.4071
Als Knoten gilt eine so gefundene Station erst, wenn sie auf dem Link das FlexNet-Init gesendet hat. Bis dahin hat sie nur die Rechte
eines Benutzers: Verbindet sie sich mit PaxNet und schickt Text oder 30 Sekunden lang nichts, erhält sie den Prompt.
:::

## NET/ROM {#netrom}

1. Vergib auf der Seite **Netz** einen **Alias** mit höchstens sechs Zeichen. Ohne Alias ist NET/ROM ausgeschaltet.
2. Trag den Nachbarn mit `NETROM` und der Qualität oder mit `INP3` ein.
3. Setze für den Kanal **NET/ROM: NODES senden und annehmen**, wenn dort Broadcasts laufen sollen. Mit INP3 tauschen die Nachbarn ihre
   Ziele über den Link aus.

NET/ROM-Nachbarn und die Knoten dahinter erreicht PaxNet über Circuits, FlexNet-Ziele über Layer 2.

## Gegenseite {#other-side}

In den Beispielen ist PaxNet DB0XYZ unter `paxnet.example.org`; beide Seiten benutzen UDP-Port 10093.

### (X)NET {#xnet}

In `AUTOEXEC.NET`, Port 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP von DB0XYZ>
router flexnet add 1 DB0XYZ
```

Für NET/ROM und INP3 statt der zweiten Zeile:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET antwortet immer an die eingetragene Adresse und den eingetragenen Port. Hinter NAT ist deshalb auf der Seite von PaxNet eine
Portweiterleitung nötig.

### LinBPQ {#linbpq}

In `bpq32.cfg` für NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 benötigt im Port `ENABLEINP3=1`, die Route `DB0XYZ,200,2,0,0,0,1` und global `PREFERINP3ROUTES=1`. LinBPQ verwirft Frames von Stationen
ohne `MAP`-Eintrag; Verbindungen über NET/ROM betrifft das nicht.

### FlexNet32 {#flexnet32}

1. Füge in FlexNet einen Kanal mit dem AXIP-Treiber hinzu. Trag IPv4-Adresse und UDP-Port von PaxNet und den eigenen Port ein; vorgegeben ist
   93.
2. Trag DB0XYZ auf diesem Kanal als Link ein.

FlexNet32 prüft Absenderadresse und Port. Hinter NAT muss der Router den Port unverändert lassen.

### PaxNet {#paxnet}

Beide Seiten tragen das Gerät und die Nachbarzeile ein. Fehlt die Zeile auf einer Seite, erscheint der Knoten dort als gewöhnlicher
Benutzer am Prompt.

## Suchwege für FIND {#find}

`FIND` ruft auf allen Kanälen, auf denen Benutzer verbinden dürfen. Einträge unter **Suchwege für FIND** ersetzen diese Vorgabe, zum
Beispiel `1` für Port 1 direkt und `1 DB0DIG` über einen Digipeater.

Über einen Nachbarknoten führt der Suchweg `14 DB0ABC`: Er gibt den Ruf weiter und findet so Stationen an seinem Einstieg. Bei FlexNet
gehört die SSID des Benutzerports dazu, zum Beispiel `14 DB0ABC-3`. Jeder Einstieg ist ein eigener Suchweg; die Antwort
nennt den, an dem die Station ist.

::: since 4.0.4064
Der Knoten im Suchweg muss kein Nachbar sein: PaxNet setzt die Knoten bis zu ihm wie bei `CONNECT` selbst ein, auch wenn der Weg
über einen anderen Port führt. Der eingetragene Port gilt, wenn PaxNet diesen Knoten dort direkt hört oder keinen Weg zu ihm kennt.
:::

PaxNet selbst gibt den Suchruf eines anderen Knotens nach einer Station, die es nicht kennt, auf allen Ports für Benutzer weiter.

## Einstellungen im Netz {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Alias** | Name in NET/ROM, leer: kein NET/ROM |
| **NODES senden alle** | Abstand der Broadcasts in Minuten, vorgegeben 60, 0 = nie |
| **Horizont** | FlexNet-Ziele mit dieser Laufzeit und mehr entfallen, 16 bis 5000, vorgegeben 3000 |
| **Suchwege für FIND** | Ports und Digipeater für `FIND` |

## Fehlersuche {#trouble}

Den Zustand zeigen `LINKS` am Prompt und **Ansicht › PaxNet-Status**, die Frames der [Monitor](page:monitor).

Zustand **Aufbau**
:   Der Nachbar antwortet nicht. Prüfe Strecke, Portnummer und Rufzeichen einschließlich SSID.

Zustand **wartet**
:   Layer 2 steht, das Netzprotokoll meldet sich nicht: Auf der Gegenseite fehlt der Eintrag, oder sie ist für das andere Protokoll
    eingerichtet.

Zustand **verbunden**, aber keine Ziele
:   Nach dem Aufbau dauert der erste Austausch bei FlexNet bis zu einigen Minuten. Bleibt die Liste leer, hält ein Zeichen in der Zeile der
    Gegenseite die Ziele zurück.

Kosten 600 kurz nach dem Aufbau
:   Die Laufzeit ist noch nicht gemessen. Der Wert sinkt mit den nächsten Messungen. FlexNet zeigt seinen Benutzern nach
    einem Ausfall des Links länger höhere Kosten, weil sein Mittelwert mit 600 beginnt; PaxNet rechnet das ab Version 4.0.4070 heraus.

»Zeile nicht verstanden«
:   Die Reihenfolge der Angaben stimmt nicht, oder die Portnummer fehlt.
