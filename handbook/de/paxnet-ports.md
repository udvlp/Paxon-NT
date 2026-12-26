Die Seite **Kanäle** unter **Extras › PaxNet** legt fest, wo der Knoten arbeitet und was auf jedem Kanal erlaubt ist.

![Die Kanäle von PaxNet mit Portnummern und Eigenschaften](scene:paxnet-channels)

## Portnummern {#numbers}

Benutzer, Sysop und die Zeilen der Einstellungen bezeichnen einen Kanal mit seiner Nummer, 0 bis 99. Vorgegeben ist
die Position in der Geräteliste, gezählt ab 0. Änderst du eine **Portnummer** im Dialog, passt Paxon die Zeilen der Nachbarn, Suchwege und
Sperrliste an.

Üblich sind niedrige Nummern für Benutzerkanäle. Sie stehen in `PARMS` und gehören in den Text für `INFO`. Dieselbe Nummer zeigt der
[Monitor](page:monitor#line).

## Eigenschaften {#properties}

Das Kästchen in der Liste schaltet PaxNet auf dem Kanal ein. Für den markierten Kanal gilt:

| Einstellung | Wirkung |
|---|---|
| **Benutzer dürfen verbinden** | aus: nur Nachbarn und was über sie kommt; für Linkstrecken |
| **Nur für PaxNet, nicht für Paxon** | das Terminal nimmt dort keine Connects an und bietet den Kanal beim Verbinden nicht an |
| **FlexNet-Nachbarn selbst finden** | siehe [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: NODES senden und annehmen** | siehe [NET/ROM](page:paxnet-neighbours#netrom) |
| **DAMA-Master** | PaxNet pollt die Benutzer des Kanals |

Ohne **Nur für PaxNet, nicht für Paxon** teilen sich Terminal und Knoten den Kanal; die Rufzeichen entscheiden, wer einen Connect erhält.

## Zugang über Internet {#internet}

Benutzer von beliebigen Adressen erreichen PaxNet über das Gerät [AXUDP-Userzugang](page:axudp-users), ohne dass sie dort eingetragen sind.
Rufzeichen sind an diesem Kanal nicht geprüft. Schalte ihn deshalb nicht für Links frei: Nachbarn erhalten ein eigenes Gerät
[AXUDP](page:axudp).

## DAMA {#dama}

Als DAMA-Master fragt PaxNet die verbundenen Stationen reihum ab, sie senden nur auf Aufforderung. Das vermeidet Kollisionen auf Kanälen, auf
denen sich die Benutzer nicht hören.

- Stationen mit Daten werden häufiger gepollt, untätige nur alle 10 Sekunden.
- Alle 30 Sekunden lässt der Master eine Pause für neue Connects.
- Auf einem Kanal darf nur ein Master arbeiten. Auf Linkstrecken bleibt DAMA aus.

Der Benutzer benötigt DAMA in Paxon nicht einzuschalten; sein Terminal erkennt den Master an dessen Frames.

::: more
Die Funktion ist mit (X)NET als Slave erprobt, noch nicht mit einem TNC an einem Funkkanal.
:::

## Mehrere Kanäle an einem Sender {#shared}

Teilen sich Kanäle einen Sender oder eine Antenne, dürfen sie nicht gleichzeitig senden. Unter **Kanäle auf einem Sender** steht je
Sender eine Zeile mit den Portnummern und der Baudrate auf Funk:

```
1 2 9600
```

Die Kanäle senden dann abwechselnd. Paxon berechnet die Sendezeit aus Länge und Baudrate; ohne Angabe gelten 1200 Bit/s. Soundmodems am
selben Funkgerät stimmen sich bereits selbst ab.

## Sendeparameter {#tx}

TX-Delay, Persistence und Slottime gehören zum Gerät und stehen unter **Extras › Einstellungen › Geräte**. Der Sysop kann das TX-Delay auch
[über Funk](page:paxnet-sysop#commands) ändern.
