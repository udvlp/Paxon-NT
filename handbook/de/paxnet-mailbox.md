::: since 4.0.4069
PaxNet hat eine eigene Mailbox. Sie ist lokal: Nachrichten bleiben am Knoten, Store and Forward gibt es nicht. Die Bedienung folgt DieBox,
die Ausgaben sind englisch. Eine andere Mailbox lässt sich ebenso [anschließen](page:paxnet-local), auch zusätzlich.
:::

## Zugang {#enter}

`MAILBOX` am Prompt des Knotens führt in die Mailbox, kurz `M` oder `MAIL`, `BBS` ebenso. Hat sie eine eigene SSID, genügt ein Connect dorthin, am Prompt `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Neue Antenne
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Treffen am Freitag

() DL1ABC de DB0XYZ>r dl1abc 4
```

Wartet Post, meldet der Knoten das beim Connect und, solange du am Prompt bist, bei jeder neuen Nachricht:
`*** 1 new message for you, MAIL shows it`

- Der erste Buchstabe eines Befehls genügt, mehrere Befehle in einer Zeile trennt `;`.
- Eine leere Zeile bricht eine lange Ausgabe ab.
- Paxon erkennt die Listen: Nachrichten lassen sich darin [markieren](page:mailbox#mark).

## Lesen {#read}

| Befehl | Wirkung |
|---|---|
| `CHECK` | Neues seit dem letzten `QUIT`, das Neueste zuerst |
| `C 10`, `C 2-`, `C 3-7` | gezählt ab der neuesten Nachricht, höchstens 50 Zeilen |
| `C < antenne` | mit diesem Text in Absender, Rubrik oder Titel |
| `LIST` | Nachrichten an dich oder in der aktuellen Rubrik |
| `L ALL 20-` | Rubrik ALL ab Nummer 20 |
| `L ALL < text` | mit diesem Text in Absender oder Titel; `L ALL + < text` sucht in den Nachrichten selbst |
| `READ` | alle Nachrichten an dich oder in der aktuellen Rubrik |
| `R ALL 12` | Nummer 12 der Rubrik ALL; mit `+` dahinter samt allen Angaben, mit `&2000` ab Byte 2000 |
| `DIR` | Rubriken mit Lebensdauer in Tagen; `DIR ALL` zeigt die Zahl der Nachrichten, `DIR INFO` die Beschreibungen |

`LIST`, `READ` und `ERASE` machen die genannte Rubrik zur aktuellen; sie steht dann in Klammern im Prompt, und `R 3-5` genügt. Bereiche
sind `7`, `3-9`, `20-` und `-5`.

## Schreiben {#send}

| Befehl | Wirkung |
|---|---|
| `S DL1ABC Treffen am Freitag` | `SEND`: persönliche Nachricht an DL1ABC |
| `S ALL Neue Antenne` | Nachricht an alle in der Rubrik ALL |
| `S ALL #7 Fieldday` | dasselbe, höchstens 7 Tage lang |
| `REPLY` | Antwort an den Absender der zuletzt gelesenen Nachricht; `REP ALL 12` antwortet auf diese |
| `ERASE` | löscht alle Nachrichten an dich oder deine eigenen in der aktuellen Rubrik; `E ALL 12` nur diese |
| `UNERASE` | holt zurück, was du seit dem letzten Aufräumen gelöscht hast |
| `T ALL 12 > SUCHE` | `TRANSFER`: verschiebt eine eigene Nachricht in eine andere Rubrik oder an ein Rufzeichen |

Ohne Titel fragt die Mailbox danach. Der Text endet mit Strg+Z oder einer Zeile, in der nur `***END` steht. Gespeichert ist er erst, wenn die
Mailbox das meldet: `Message stored: DL1ABC 4, 412 bytes.` Reißt die Verbindung vorher ab, ist die Nachricht verloren.

Anstelle des Textes nimmt die Mailbox eine Datei mit AutoBIN an und gibt sie beim Lesen ebenso wieder aus, siehe
[Dateien senden](page:send-files). `7Plus` geht als gewöhnlicher Text.

::: warning
In der Mailbox sehen eine persönliche Nachricht nur Absender, Empfänger und Sysop. Über Funk geht sie offen hinaus, und niemand prüft die
Rufzeichen: Vertrauliches gehört nicht hinein.
:::

## Übrige Befehle {#others}

| Befehl | Wirkung |
|---|---|
| `NAME Tom` | Name für die Begrüßung |
| `USERS` | Stationen in der Mailbox; `U DL2XYZ` zeigt den letzten Login |
| `MSG DL2XYZ Hallo` | eine Zeile an eine Station, die in der Mailbox oder am Prompt des Knotens ist |
| `INFO` | Text des Betreibers |
| `HELP` | Liste der Befehle; `H READ` erklärt einen |
| `QUIT` | verlässt die Mailbox; alles gilt als gesehen |
| `BYE` | verlässt sie ebenfalls, Neues bleibt aber neu |

Nach einem Connect zur SSID der Mailbox trennen `QUIT` und `BYE` die Verbindung, sonst führen sie zurück zum Prompt des Knotens.

::: since 4.0.4070
| Befehl | Wirkung |
|---|---|
| `USERS *` | alle Verbindungen des Knotens, wie `USERS` an seinem Prompt |
| `VERSION` | Version des Knotens |
| `CONVERS 7` | verlässt die Mailbox wie `QUIT` und wechselt in den [Convers](page:convers), hier auf Kanal 7 |
| `WIDTH 60` | Spalten deines Bildschirms: Die Listen werden darauf gekürzt |
| `CHARSET utf8` | Zeichensatz deines Bildschirms, für die Zeilen von `MSG`; Nachrichten bleiben, wie sie geschrieben wurden |

Diese Wörter gelten nur ausgeschrieben, ebenso `EXIT` wie `QUIT`, `TALK` wie `MSG` und `WHO` wie `USERS`; ein `/` davor stört nicht.
`WIDTH` und `CHARSET` gelten für den [ganzen Knoten](page:paxnet-visitor#others). Die Nummer darf direkt hinter dem Buchstaben stehen:
`R12`, `L5-9`, `E3`.

Die Mailbox antwortet in der Form des [Prompts](page:paxnet-visitor#prompt). `HELP` und die Antwort auf eine leere Zeile zeigen, welche
Buchstaben eines Befehls genügen.
:::

## Einrichten {#setup}

1. Wähle **Extras › PaxNet** und die Seite **Mailbox**.
2. Kreuze **Mailbox einschalten** an.
3. Trag die Rubriken ein.
4. Klicke auf **OK**.

![Die Seite »Mailbox« mit drei Rubriken](scene:mailbox-settings)

Je Zeile steht eine Rubrik, `Name [Tage] [S] Beschreibung`:

| Zeile | Wirkung |
|---|---|
| `ALL 90 Alles für alle` | Nachrichten bleiben 90 Tage, das gilt auch ohne Angabe |
| `SYSOP 0 S Vom Sysop` | sie bleiben unbegrenzt, und nur der Sysop schreibt dort |

Der Name besteht aus höchstens 8 Buchstaben, Ziffern, `-` und `_` und darf kein Rufzeichen sein. Benutzer legen keine Rubriken an.

| Einstellung | Bedeutung |
|---|---|
| **Eigene SSID** | SSID aus dem Bereich von PaxNet, die direkt in die Mailbox führt; die erste bleibt dem Knoten. Eine Station mit `LOCAL` unter derselben SSID geht vor |
| **Gelesene behalten**, **Ungelesene behalten** | Tage, die persönliche Nachrichten bleiben, 0 = unbegrenzt |
| **Größe je Nachricht** | in kB, 1 bis 1000 |
| **Nachrichten je Station, Tag** | was eine Station in 24 Stunden schreiben darf, 0 = beliebig viel |
| **Speicher insgesamt** | in MB; ist er voll, nimmt die Mailbox nichts mehr an |

Abgelaufenes und Gelöschtes entfernt PaxNet täglich nach 4 Uhr. Die Zahl der Nachrichten steht im [PaxNet-Status](page:paxnet-operation#status).
Eine [Bake](page:beacon-aprs#variables) mit der Variablen `%M` nennt die Stationen, für die Post da ist.

## Sysop {#sysop}

Wer am Knoten als [Sysop](page:paxnet-sysop) angemeldet ist, ist es auch in der Mailbox; `SYSOP` meldet dort ebenso an. Er liest und löscht
alles.

| Befehl | Wirkung |
|---|---|
| `D USER` | Benutzer der Mailbox |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: diese Nachrichten bleiben 30 Tage, mit `#0` unbegrenzt |
| `KILL DL1ABC` | entfernt eine Station mit allen Nachrichten von ihr und an sie |

Die Rubriken bearbeitet er am Prompt des Knotens mit `READ R` und `WRITE R`.

## Fehlersuche {#trouble}

`*** no such board`
:   Die Rubrik gibt es nicht. `DIR` zeigt die vorhandenen.

`*** a local mailbox: nothing goes on to`
:   Hinter dem Empfänger steht `@` mit einer anderen Mailbox. Dorthin wird nichts weitergeleitet, und gespeichert ist nichts.

`*** the mailbox is full`
:   **Speicher insgesamt** ist erreicht.

Der Connect zur SSID der Mailbox führt an den Prompt
:   Die Mailbox ist ausgeschaltet, oder unter **Eigene SSID** steht eine andere.
