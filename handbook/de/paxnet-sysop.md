Der Sysop ändert die Einstellungen des Knotens am Prompt, auch über Funk. Die Befehle entsprechen weitgehend denen von FlexNet.

## Passwort {#password}

Trag unter **Extras › PaxNet** ein **Sysop-Passwort** mit mindestens 20 Zeichen ein, besser mehr als 40 zufällige Zeichen. Ein kürzeres
schaltet den Zugang von außen ab. Über Funk lässt es sich nicht ändern.

## Anmeldung {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

Die Zahlen sind Positionen im Passwort, gezählt ab 1. Die Antwort enthält die Zeichen an diesen Stellen in dieser Reihenfolge und ohne
Zwischenraum; davor und dahinter darf beliebiger Text stehen, die Zeile höchstens 80 Zeichen lang sein. Bei Erfolg
antwortet der Knoten mit `*** ok`, bei Misserfolg erscheint nur der Prompt. Ob die Anmeldung noch gilt, zeigt `MODE`.

Paxon beantwortet die Abfrage selbst, wenn für die Station ein Passwort der Art **Sysop** mit dem Verfahren `BayCom` eingetragen ist, siehe
[Passwörter](page:passwords).

Nach drei falschen Antworten ist die Station auf diesem Port 60 Minuten gesperrt. `*** not possible` bedeutet Sperre oder fehlendes
Passwort. Die Anmeldung gilt bis zum Ende der Verbindung.

::: warning
Alles Übertragene ist mitlesbar. Jede Anmeldung gibt fünf Zeichen des Passworts preis, und Absenderrufzeichen lassen sich fälschen. Nach der
Anmeldung gilt alles auf dieser Verbindung als vom Sysop: Wer unter demselben Rufzeichen sendet, kann Befehle einschleusen. Benutze ein
langes, zufälliges Passwort nur für diesen Knoten und wechsle es nach vielen Anmeldungen.
:::

## Betreiber am Rechner {#local}

Über den Kanal »PaxNet« im Dialog **Verbinden** und mit `paxon-core --node` bist du ohne Passwort Sysop. Änderungen gelten hier sofort und
ohne Bestätigung.

## Befehle {#commands}

| Befehl | Wirkung |
|---|---|
| `MY DB0XYZ 0 9` | Rufzeichen und SSID-Bereich |
| `L 2 DB0ABC` | Nachbar eintragen, Zeile wie auf der Seite [Nachbarn](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | Nachbar entfernen |
| `MODE` | Ports mit Eigenschaften und TX-Delay |
| `MODE 1 +mk` | Eigenschaften von Port 1 neu festlegen; was nicht genannt ist, ist aus |
| `P N 2 5` | Port 5 erhält Nummer 2 |
| `P I 30` | Minuten bis zum Disconnect untätiger Benutzer, wie `SET TIMEOUT` |
| `P T 25 1` | TX-Delay von Port 1, in 10 ms |
| `SET ALIAS GIESS` | Alias in NET/ROM |
| `SET HORIZON 3000` | Horizont, ebenso `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | Text oder Liste ausgeben |
| `WRITE I` | Text oder Liste ersetzen |
| `KILL 12` | Verbindung trennen, Nummer aus `USERS` |
| `RESET 2 DB0ABC` | Link zum Nachbarn neu aufbauen |
| `COMMIT` | Änderungen auf Probe übernehmen (bis 4.0.4073 `OK`) |

`H` listet nach der Anmeldung auch diese Befehle.

Zeichen für `MODE`: `+` PaxNet auf dem Port ein, `-` aus, `a` FlexNet-Nachbarn selbst finden, `m` DAMA-Master, `n` `NODES`, `k` nur Knoten,
`p` nur für PaxNet.

::: since 4.0.4066
Auf Kanälen mit der Eigenschaft [nur Zugang](page:paxnet-ports#access) gelten nur `+` und `-`.
:::

Nach `P T` startet der Port neu; seine Verbindungen enden dabei.

Ein Port, über den du verbunden bist, startet oder endet erst 10 Sekunden nach der Antwort, damit sie dich noch erreicht, jeder andere
sofort (bis 4.0.4074 jeder laufende Port nach 20 Sekunden). Kommst du über NET/ROM, wartet jeder laufende Port.

::: since 4.0.4060
| Befehl | Wirkung |
|---|---|
| `MONITOR` | liest auf allen Ports mit, bis zu einer leeren Zeile |
| `MONITOR 1 DL*` | nur Port 1 und nur Rufzeichen, die auf das Muster passen; auch mehrere Ports sind möglich |

`TRACE` ist dasselbe. Frames der eigenen Verbindung und der Verbindungen anderer Sysops, die ebenfalls mitlesen, auch an einem anderen
Knoten auf der Frequenz, zeigt der Knoten nicht, da jede Zeile neue Frames auslöste. Wer über NET/ROM kommt, sieht die Links zwischen
NET/ROM-Knoten nicht. Kommt der Link nicht nach, entfallen Zeilen: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Befehl | Wirkung |
|---|---|
| `PING 1:DB0ABC` | fünf TEST-Frames an eine Station und die Laufzeit der Antworten in ms, bis zu einer Zeile; ohne Port wählt der Knoten den Weg wie bei `CONNECT` |
| `CAL 2 5` | Port 2 sendet 5 Minuten lang ein Testsignal zum Einstellen des Hubs, ohne Angabe eine Minute, höchstens 60; `CAL 2 0` beendet es |
| `TALK * Neustart um 20 Uhr` | schickt allen am Prompt und im Convers eine Zeile |
| `STAT R` | setzt die Zähler von `STAT` und `PARMS` zurück; `STAT` zeigt danach, seit wann sie laufen |
| `P P 63 1` | Persistenz von Port 1, 0 bis 255 |
| `P W 10 1` | Slottime von Port 1, in 10 ms |
| `RESET 2` | schließt Port 2 und öffnet ihn neu, zum Beispiel wenn der TNC hängt |
| `MODE` | zeigt auch Persistenz, Slottime und Zustand: `ok`, `starting`, `down` mit der Dauer des Ausfalls oder die Zeit bis zum Neustart |

Verfügbar ist `CAL` bei 6PACK, SRP, PR430 und Soundmodem, das den Wechsel zwischen `Mark` und `Space` sendet, siehe
[Kalibrieren](page:devices#calibrate). Verbindungen auf dem Port ruhen währenddessen, auch die eigene.

Für `P P` und `P W` gilt dasselbe wie für `P T`. Auch `RESET 2` beendet die Verbindungen des Ports. Ist der Port dein einziger Weg zum
Knoten, sperrt dich ein gescheiterter Neustart aus.
:::

::: since 4.0.4074
`P T`, `P P` und `P W` wirken sofort und ohne Neustart; die Verbindungen bleiben erhalten. Nur ein AATiS-Modem und ein TNC mit IPKISS
starten neu.

| Befehl | Wirkung |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | Port 16 über AXUDP zu dieser Adresse: eigener UDP-Port 1234, dort 2345, Name DB0ABC |
| `ATTACH 17 AXIP node.example.org` | Port 17 über AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | Port 18 über IPKISS zu einem TNC; `AXIP` dahinter: direkt über IP, `NOCRC`: der TNC sendet keine Prüfsumme |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | Port 3 mit einem 6PACK-TNC an dieser seriellen Schnittstelle: 38400 Baud, TNC 1 im Ring, Name 2m |
| `ATTACH 4 KISS COM3 9600` | Port 4 mit einem KISS-TNC |
| `ATTACH 5 DIREWOLF localhost` | Port 5 über Direwolf auf dem eigenen Rechner |
| `ATTACH` | Ports, die `ATTACH` anlegen kann, jeweils als Zeile zum Eintippen |
| `ATTACH ?` | serielle Schnittstellen des Rechners und die Ports daran |
| `DETACH 16` | entfernt Port 16 |

| Gerät | Mögliche Angaben hinter Schnittstelle oder Adresse |
|---|---|
| `6PACK`, `SRP` | Baudrate, `K`: Nummer des TNC im Ring |
| `KISS` | Baudrate, `K`: KISS-Port, `SMACK`, `RMNC` oder `NOCRC`: Prüfsumme |
| `TNC7MULTI` | Baudrate, `R`: Geschwindigkeit auf dem Kanal |
| `PR430` | keine |
| `AATIS` | statt der Schnittstelle `AS296` oder `AS607`, kann entfallen; Baudrate auf dem Kanal |
| `DIREWOLF`, `AGWPE` | `D`: TCP-Port, `K`: Funkkanal |

Die Angaben hinter der Adresse und der Name können entfallen; ohne Angabe sind die UDP-Ports 10093 bei AXUDP und 93 bei IPKISS. Ist die
Nummer schon vergeben, erhält der Port die neuen Werte und behält alle nicht genannten, seine Nummer und seine Nachbarn. Ein neuer Port
arbeitet sofort. Ein laufender startet neu oder endet; seine Verbindungen enden dabei. Beide Befehle gelten über Funk [auf
Probe](page:paxnet-sysop#trial). Nach `DETACH` bleiben die Nachbarn für die Nummer eingetragen, `L -` entfernt sie.

Unter Linux braucht der Dienst für AXIP und IPKISS [Rechte](page:paxnet-headless#rights), die nur am Rechner vergeben werden. Richte sie vor
dem ersten `ATTACH` ein: Ohne sie ist der Port zwar eingetragen, arbeitet aber nicht, und `MODE` zeigt `down`.

Ein weiterer TNC am selben Ring oder KISS-Port desselben TNC übernimmt Baudrate und übrige Werte vom ersten. TXDELAY, Persistenz und Slottime
stellst du mit `P T`, `P P` und `P W` ein. Soundmodem, Hostmode-TNCs, PACTOR-Modems, FlexNet und AXUDP für Benutzer richtest du am Rechner ein.
:::

## Texte und Listen {#texts}

| Kennung | Inhalt |
|---|---|
| `C` | Begrüßung |
| `I`, `A`, `H` | Antworten auf `INFO`, `AKTUELL`, `HELP` |
| `B` | Baken |
| `S` | Suchwege für `FIND` |
| `T` | Kanäle auf einem Sender |
| `V` | Partner des Convers |
| `X` | Sperrliste |

::: since 4.0.4060
`M` steht für die [eigenen Befehle](page:paxnet-setup#commands) des Knotens. Änderungen daran gelten sofort.
:::

::: since 4.0.4069
`R` enthält die Rubriken der [Mailbox](page:paxnet-mailbox#setup), je Zeile `Name [Tage] [S] Beschreibung`. Änderungen gelten sofort.
:::

`WRITE` nimmt Zeilen entgegen, bis `/EX` folgt. `/AB` verwirft die Eingabe. Ein Text darf 8000 Zeichen lang sein.

## Änderungen auf Probe {#trial}

Was den Sysop aussperren könnte, gilt über Funk zunächst 10 Minuten:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Trenne die Verbindung und connecte den Knoten neu.
2. Melde dich mit `SYSOP` an.
3. Gib `COMMIT` (bis 4.0.4073 `OK`) ein; die Antwort ist `*** kept`.

Ohne `COMMIT` stellt PaxNet nach Ablauf den alten Stand wieder her. Sofort gelten `SET TIMEOUT`, Texte, Baken, Suchwege und Convers-Partner.

::: since 4.0.4074
| Befehl | Wirkung |
|---|---|
| `PENDING` | zeigt die Änderungen auf Probe als Eingabezeilen mit dem Rufzeichen des Sysops und die Restzeit |
| `ROLLBACK` | stellt den alten Stand sofort wieder her, auch ohne neue Verbindung |

Muss für `ROLLBACK` der Port neu starten oder entfallen, über den du verbunden bist, geschieht das nach 10 s; bis dahin nimmt PaxNet keine
Änderungen auf Probe an.
:::

## Protokoll {#log}

Anmeldungen und Änderungen stehen mit Rufzeichen im Protokoll `paxon-core.log`.
