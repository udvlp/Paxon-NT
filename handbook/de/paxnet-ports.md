Die Seite **Kanäle** unter **Extras › PaxNet** legt fest, wo der Knoten arbeitet und was auf jedem Kanal erlaubt ist.

![Die Kanäle von PaxNet mit Portnummern und Eigenschaften](scene:paxnet-channels)

## Portnummern {#numbers}

Benutzer, Sysop und die Zeilen der Einstellungen bezeichnen einen Kanal mit seiner Nummer, 0 bis 99. Vorgegeben ist
die Position in der Geräteliste, gezählt ab 0. Änderst du eine **Portnummer** im Dialog, passt Paxon die Zeilen der Nachbarn, Suchwege und
Sperrliste an.

Üblich sind niedrige Nummern für Benutzerkanäle. Sie stehen in `PARMS` und gehören in den Text für `INFO`. Dieselbe Nummer zeigt der
[Monitor](page:monitor#line).

::: since 4.0.4067
Eine Zahl hinter dem Knoten im Pfad eines UI-Frames bezeichnet ebenfalls den Kanal: Mit dem Pfad `DB0XYZ 2` geht es auf Port 2 hinaus.
PaxNet nimmt die Zahl aus dem Pfad.
:::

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

## Hostmode-TNCs und PC/FlexNet {#access}

::: since 4.0.4066
Auf den Kanälen dieser Geräte bietet PaxNet nur Zugang: Stationen connecten den Knoten dort, und vom Prompt aus sind Stationen auf dem Kanal
erreichbar. Die Kanäle stehen in der Liste, sobald das Gerät läuft, sind ausgeschaltet und tragen die Eigenschaft **nur Zugang**.

| | Auf diesen Kanälen |
|---|---|
| möglich | Connects zum Prompt, zu Zielen und Nachbarn auf anderen Kanälen, zu Stationen auf dem Kanal, gehörte Stationen, Baken |
| nicht möglich | Nachbarn, Digipeating, `FIND`, `PING`, DAMA-Master |

- Jedes Rufzeichen von PaxNet belegt einen Kanal des Hostmode-TNCs, nach denen von Paxon. Stelle nicht mehr SSIDs ein, als der TNC Kanäle
  frei hat.
- Nach außen ruft PaxNet mit dem Rufzeichen des Benutzers und umgekehrter SSID: aus `DL1ABC-1` wird `DL1ABC-14`.
- Verbindungen über diese Kanäle enden bei einem Neustart des Cores.
- `PC/FlexNet` und PaxNet benötigen verschiedene Rufzeichen.
- Beherrscht der TNC [6PACK](page:sixpack) oder [KISS](page:kiss), richte ihn besser so ein: Dann gelten diese Grenzen nicht.

Die Funktion ist noch nicht mit einem TNC oder `PC/FlexNet` erprobt.
:::

## Zugang über Internet {#internet}

Benutzer von beliebigen Adressen erreichen PaxNet über das Gerät [AXUDP-Userzugang](page:axudp-users), ohne dass sie dort eingetragen sind.
Rufzeichen sind an diesem Kanal nicht geprüft. Schalte ihn deshalb nicht für Links frei: Nachbarn erhalten ein eigenes Gerät
[AXUDP](page:axudp).

## Anmeldung am AXUDP-Userzugang {#login}

::: since 4.0.4074
In den Eigenschaften des Geräts [AXUDP-Userzugang](page:axudp-users) lässt sich auf der Seite **Anmeldung** festlegen, dass sich Stationen
erst bei [PaxNet](page:paxnet-overview) anmelden. Vorher nimmt der Zugang von einer Station nur Connects zu PaxNet selbst an, und dort hat
sie nur den Prompt: keine Connects weiter, kein Digipeating, kein Convers, keine Mailbox.

1. Nimm den Port bei PaxNet in Betrieb, siehe [Eigenschaften](page:paxnet-ports#properties).
2. Schalte **Stationen melden sich bei PaxNet mit LOGIN an** ein.
3. Trag unter **Freigeschaltet** je Zeile ein Rufzeichen ohne SSID und dahinter sein Passwort ein, mindestens 20 Zeichen. Es gilt für alle SSIDs.
4. Gib jedem Benutzer sein Passwort auf einem vertraulichen Weg, nicht über Funk und nicht über den Zugang.

Der Benutzer verbindet sich mit PaxNet, gibt [`LOGIN`](page:paxnet-visitor#others) ein und beantwortet die Abfrage von fünf Positionen seines
Passworts.

- Die Anmeldung gilt für alle SSIDs des Rufzeichens an dieser Adresse, auch nach dem Disconnect und für weitere Connects. Sie endet mit
  einer anderen Adresse, nach einer Stunde ohne Lebenszeichen und wenn du das Rufzeichen austrägst. Mit Keepalive bleibt sie erhalten.
- Nach drei falschen Antworten ist das Rufzeichen 60 Minuten gesperrt.
- Der Zugang sendet nicht angemeldeten Stationen nur, was für sie selbst bestimmt ist, keine Baken.
- Auch der Sysop meldet sich hier zuerst mit `LOGIN` an, dann mit `SYSOP`.
- Nachbarknoten können sich nicht anmelden. Sie brauchen ein Gerät [AXUDP](page:axudp) mit fester Adresse.

AXUDP bleibt unverschlüsselt: Jede Anmeldung gibt fünf Zeichen des Passworts preis, und wer die Adresse eines angemeldeten Benutzers
fälscht, kann in seinem Namen senden. Benutze lange, zufällige Passwörter und wechsle sie gelegentlich.
:::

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
