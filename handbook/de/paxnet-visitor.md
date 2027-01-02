Diese Seite beschreibt PaxNet aus der Sicht eines Benutzers. Die Befehle folgen dem Vorbild von FlexNet.

## Connect und Prompt {#prompt}

Connecte den Knoten wie jede Station. Er meldet sich mit Version, Begrüßung und dem Prompt `=>`.

![Ein Benutzer am Prompt von PaxNet, weiter nach DB0DEF](scene:paxnet-prompt)

Befehle lassen sich abkürzen, Groß- und Kleinschreibung ist gleichgültig. Bei Mehrdeutigkeit gilt: `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Eine Leerzeile bringt den Prompt zurück.

::: since 4.0.4070
Prompt, [Convers](page:convers) und [Mailbox](page:paxnet-mailbox) antworten in derselben Form:

- Meldungen beginnen mit `*** `, klein geschrieben und ohne Punkt. Ein Syntaxfehler nennt die Schreibweise,
  `*** usage: CONVERS [channel]`, ein unbekanntes Wort die Hilfe: `*** unknown command XYZ, H for help`.
- Vor jedem Prompt steht eine Leerzeile, mehrzeilige Antworten stehen zwischen Leerzeilen.
- Was ungefragt kommt (`TALK`, neue Post, eine späte Antwort von `FIND`), steht für sich zwischen Leerzeilen; danach folgt der Prompt erneut.
- Zeitpunkte lauten `24.12.26 14:05`, Dauern `5m`, `4h05m` oder `3d04h`.
- `HELP` schreibt von jedem Befehl die Buchstaben groß, die genügen: `MHeard`, `SETSearch`.
- Eine leere Zeile bricht eine Ausgabe ab, die noch läuft.

Die Wörter der anderen Teile gelten ausgeschrieben auch hier: `BYE` und `EXIT` wie `QUIT`, `MSG` wie `TALK`, `WHO` wie `USERS`. Ein `/` vor
einem Befehl stört nicht: `/quit`, `/help`, `/who`.
:::

## Weiterverbinden {#connect}

| Eingabe | Wirkung |
|---|---|
| `C DB0DEF` | Connect zu DB0DEF, PaxNet wählt den Weg |
| `C DB0DEF-5` | mit SSID |
| `C 2:DL2ABC` | direkt auf Port 2 |
| `C 2:DL2ABC DB0DIG` | auf Port 2 über den Digipeater DB0DIG |
| `C GIESS` | NET/ROM-Knoten über seinen Alias |
| `C -8` | dasselbe Rufzeichen wie der Knoten, SSID 8 |

::: since 4.0.4060
Der Betreiber kann [eigene Befehle](page:paxnet-setup#commands) anlegen, die zu einer bestimmten Station verbinden, zum Beispiel `DX` zum
DX-Cluster. `HELP` führt sie auf.
:::

Ohne Portangabe sucht PaxNet den Weg in dieser Reihenfolge: Ziele von FlexNet, Knoten von NET/ROM, zuletzt gehörte Stationen.

Während `link setup...` bricht jede Eingabe den Aufbau ab. Trennt das Ziel, bist du wieder am Prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Meldung | Ursache |
|---|---|
| `*** failure with` | keine Antwort vom Ziel |
| `*** busy from` | Ziel lehnt den Connect ab |
| `*** can't route` | kein Weg bekannt |
| `*** no such port` | Portnummer unbekannt, siehe `PARMS` |
| `*** loop detected` | Ziel ist der Knoten selbst, das eigene Rufzeichen, oder der Weg führt zurück |
| `*** too many digis` | mehr als sechs Digipeater; zwei der acht Felder belegt der Knoten |
| `Link failure with` | die Verbindung zum Ziel ist abgerissen |

## Ziele und Wege {#destinations}

| Befehl | Ausgabe |
|---|---|
| `DEST` | alle Ziele von FlexNet mit SSID-Bereich und Laufzeit in 1/10 s |
| `DEST DB0*` | Auswahl, `*` und `?` als Platzhalter |
| `DEST < DB0ABC` | Ziele über den Nachbarn DB0ABC |
| `DEST DB0DEF` | Laufzeit und Weg zu DB0DEF |
| `DEST DB0DEF *` | Laufzeit über jeden Nachbarn |
| `DEST > DB0DEF` | Weg mit den Laufzeiten der Teilstrecken |
| `NODES` | Knoten von NET/ROM; mit `*` ausführlich |
| `NODES DB0NET` | Weg zu einem Knoten und zurück |
| `LINKS` | Nachbarn mit Protokoll, Zahl der Ziele, Kosten, Laufzeit und Zustand |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

Der Weg trifft kurz nach der ersten Zeile ein, da ihn die Knoten unterwegs ergänzen.

## Stationen finden {#stations}

| Befehl | Ausgabe |
|---|---|
| `MHEARD` | zuletzt gehörte Stationen, höchstens 25 |
| `MHEARD 1 DL*` | nur Port 1, nur passende Rufzeichen |
| `USERS` | Verbindungen über den Knoten |
| `FIND DL2ABC` | sucht eine Station |

`FIND` sieht zuerst bei den Verbindungen des Knotens, im Convers und bei den Zielen nach: `*** DL2ABC is connected on port 19`. Ist die
Station dort nicht zu finden, ruft der Knoten sie bis zu 35 Sekunden lang auf seinen Suchwegen. Die Antwort nennt den Port und
den Digipeater, an dem die Station ist, `*** DL2ABC found on port 1 via DB0ABC`, oder wann sie zuletzt gehört wurde. Eine leere Zeile bricht
die Suche ab.

::: since 4.0.4061
Der Convers führt Stationen ohne SSID. Mit SSID, `FIND DL2ABC-7`, sucht der Knoten deshalb weiter und nennt den Convers erst, wenn er
die Station nicht findet: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Befehl | Ausgabe |
|---|---|
| `SETSEARCH` | Suchwege von `FIND`; der Sysop ändert sie mit `WRITE S` |
:::

::: since 4.0.4064
| Befehl | Ausgabe |
|---|---|
| `FIND DL2ABC DB0ABC` | sucht die Station nur an DB0ABC; den Weg dorthin sucht der Knoten wie bei `CONNECT` |
:::

## Übrige Befehle {#others}

| Befehl | Ausgabe |
|---|---|
| `CONVERS 7` | wechselt in den [Convers](page:convers), hier auf Kanal 7 |
| `INFO`, `AKTUELL` | Texte des Betreibers |
| `PARMS` | Ports mit Namen, Art, Verbindungen, Frames und Datenmenge |
| `STAT` | Laufzeit und Zähler des Knotens |
| `BEACONS` | Baken des Knotens |
| `MYCALL` | Rufzeichen des Knotens |
| `VERSION` | Version, System und Copyright |
| `SYSOP` | Anmeldung des [Sysops](page:paxnet-sysop) |
| `HELP` | Liste der Befehle oder Text des Betreibers |
| `QUIT` | Disconnect |

::: since 4.0.4063
| Befehl | Ausgabe |
|---|---|
| `HELP FIND` | Einzelheiten zu einem Befehl, auf Englisch; auch gekürzt (`H F`) und für die eigenen Befehle des Betreibers |

Befehle des Sysops erklärt der Knoten nur nach der Anmeldung.
:::

::: since 4.0.4065
| Befehl | Ausgabe |
|---|---|
| `LINKS *` | wie lange jeder Link steht, und seine letzten 16 Laufzeiten in 1/10 s, die neueste zuerst |
| `PARMS` | zeigt bei einem ausgefallenen Port `down` statt der Zahl der Verbindungen |
| `PARMS *` | I-Frames je Port: gesendet und wiederholt, Anteil ohne Wiederholung, empfangen und erneut empfangen, abgerissene Links |
| `TALK DL2ABC Hallo` | schickt DL2ABC eine Zeile; ohne SSID an jede SSID |

`TALK` erreicht Stationen am Prompt und im Convers. Wer weiterverbunden ist, erhält nichts, damit die Zeile keine Daten stört.
:::

::: since 4.0.4069
| Befehl | Ausgabe |
|---|---|
| `MAILBOX` | führt in die [Mailbox](page:paxnet-mailbox) des Knotens, ebenso `BBS` |

Ist sie ausgeschaltet, antwortet der Knoten mit `*** unknown command`.
:::

::: since 4.0.4070
| Befehl | Wirkung |
|---|---|
| `WIDTH 40` | Spalten deines Bildschirms; unter 80 bricht der Knoten seine Antworten an Leerzeichen um, mit `0` nie |
| `CHARSET utf8` | Zeichensatz deines Bildschirms: `iso`, `ibm`, `utf8` oder `ascii`; in ihm kommen die Zeilen von `TALK` an |

Ohne Wert zeigen beide, was gilt, `SET` zeigt beides. Die Angaben gelten ebenso im [Convers](page:convers#display) und für die Listen der
[Mailbox](page:paxnet-mailbox#others); der Knoten merkt sie sich je Rufzeichen.

`TALK` kommt als `*** talk from DL2ABC: Hallo` an. Der Knoten verabschiedet sich mit `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Befehl | Wirkung |
|---|---|
| `LOGIN` | Anmeldung mit Passwort auf einem Port, der sie verlangt, zum Beispiel am [AXUDP-Userzugang](page:paxnet-ports#login) |

Dort antwortet der Knoten vorher auf `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` und die Befehle des
Betreibers mit `*** LOGIN first`. Das Passwort bekommst du vom Sysop. Die Abfrage gleicht der von [`SYSOP`](page:paxnet-sysop#login); Paxon
beantwortet sie selbst, wenn für den Knoten ein Passwort der Art **Benutzer** mit dem Verfahren `BayCom` eingetragen ist, siehe
[Passwörter](page:passwords).
:::

Ohne Verkehr trennt der Knoten nach der eingestellten Zeit, in der Vorgabe nie, mit `*** timeout`.
