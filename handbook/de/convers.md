Der Convers ist eine Konferenz in Kanälen. PaxNet enthält einen eigenen Convers-Server nach dem Protokoll von ppconvers, der sich mit denen
anderer Knoten verbinden lässt.

## Einstieg {#start}

Am Prompt des Knotens wechselt `CONVERS 7` auf Kanal 7; ohne Nummer auf Kanal 0. Gültig sind 0 bis 32767.

![Kanal 7 im Convers mit Teilnehmern an zwei Knoten](scene:convers)

- Text ohne `/` geht an alle auf dem Kanal.
- `/personal Anna, Musterstadt` gibt Name und Standort bekannt; der Server merkt sich den Text dauerhaft.
- `/quit` beendet den Convers und führt zum Prompt zurück.

Befehle lassen sich abkürzen. Der Leerlauf-Timeout des Knotens gilt im Convers nicht.

::: since 4.0.4070
Die Zeilen des Servers beginnen mit `*** `, klein geschrieben und ohne Punkt, wie am [Prompt](page:paxnet-visitor#prompt). Beim Einstieg
nennt er die Zahl der Teilnehmer und den Kanal, beim Verlassen steht `*** 73 de db0xyz`.

- `/help who` zeigt die Zeilen der Hilfe zu einem Befehl; die Hilfe schreibt die Buchstaben groß, die genügen.
- `/mail` wechselt direkt in die [Mailbox](page:paxnet-mailbox) des Knotens, sofern er eine hat.
- Eine Zeile, die nur aus `quit`, `bye`, `exit` oder `help` besteht, geht nicht an den Kanal: Der Server nennt den Befehl mit `/`.
:::

::: since 4.0.4069
Andere Knoten und Server trennen, wer lange nichts sendet. Paxon schickt deshalb im Convers 25 Minuten nach der letzten eigenen Zeile eine
Leerzeile, die weder die anderen noch du selbst sehen. Im Chat von BPQ geschieht das nicht.
:::

## Kanäle {#channels}

| Befehl | Wirkung |
|---|---|
| `/channel 9` | tritt Kanal 9 bei oder macht ihn zum aktuellen; die übrigen bleiben bestehen |
| `/leave 9` | verlässt Kanal 9 |
| `/list` | Kanäle mit Thema und Teilnehmern |
| `/topic Antennen` | setzt das Thema, `/topic @` löscht es |
| `/invite dl2abc` | lädt auf den aktuellen Kanal ein |

## Teilnehmer {#users}

| Befehl | Ausgabe |
|---|---|
| `/who` | Kanäle und Teilnehmer |
| `/who *` | Teilnehmer des aktuellen Kanals, ausführlich |
| `/who @db0abc` | Teilnehmer an einem Server |
| `/online` | alle Teilnehmer, je einer pro Zeile |
| `/whois dl2abc` | Angaben zu einem Teilnehmer |
| `/notify +dl2abc` | meldet, wenn die Station erscheint |
| `/filter +dl3abc` | blendet ihre Beiträge aus, mit `-` wieder ein |

## Nachrichten {#messages}

| Befehl | Wirkung |
|---|---|
| `/msg dl2abc Text` | private Nachricht |
| `/msg #9 Text` | an einen anderen Kanal, dem du beigetreten bist |
| `/query dl2abc` | alles Weitere nur an diese Station, `/query` hebt das auf |
| `/all Text` | an alle Kanäle, denen du beigetreten bist |
| `/me baut ab` | Beschreibung einer Handlung |
| `/away Abendessen` | als abwesend melden, `/away` hebt es auf |

Private Nachrichten sind nur im Convers privat. Auf Funk kann sie jeder mitlesen.

## Kanalmodi {#modes}

Wer einen Kanal ab 1 eröffnet, ist dessen Operator. `/mode` zeigt die Modi, `/mode +pt` setzt sie, `/mode -p` hebt sie auf.

| Modus | Bedeutung |
|---|---|
| `p` | Zutritt nur mit Einladung |
| `t` | nur Operatoren setzen das Thema |
| `m` | nur Operatoren schreiben |
| `s` | Nummer für Außenstehende verborgen |
| `i` | Kanal für Außenstehende unsichtbar |
| `l` | nur auf diesem Server |

`/mode o dl2abc` ernennt einen weiteren Operator.

## Darstellung {#display}

| Befehl | Wirkung |
|---|---|
| `/width 0` | Zeilenumbruch dem Terminal überlassen, sonst Zahl der Spalten |
| `/charset utf8` | Zeichensatz: `iso`, `ibm`, `utf8` oder `ascii`; für Paxon passt `iso` |
| `/verbose` | Kommen und Gehen anzeigen oder nicht |

::: since 4.0.4070
`/width` und `/charset` gelten für den ganzen Knoten: am [Prompt](page:paxnet-visitor#others) und in der Mailbox heißen sie `WIDTH` und
`CHARSET`.
:::

::: since 4.0.4066
Paxon zeigt den Convers jedes Knotens einheitlich an: Der Text einer Nachricht beginnt immer nach 10 Zeichen, auch in Folgezeilen und bei
kurzen Rufzeichen.
:::

::: since 4.0.4069
Die eigenen Zeilen zeigt Paxon wie der Server die der anderen: hinter dem Rufzeichen mit Doppelpunkt oder, sobald eine Zeile ohne kommt,
ohne.
:::

## Verbund und Server {#net}

| Befehl | Ausgabe |
|---|---|
| `/hosts` | Server im Verbund mit Laufzeit und Zahl der Teilnehmer |
| `/hosts db0def` | Weg zu einem Server |
| `/links` | Links dieses Servers |
| `/sysinfo db0abc` | Angaben des Betreibers |
| `/time`, `/uptime`, `/version` | Uhrzeit, Laufzeit und Version des Servers |
| `/beep` | Signalton zum Test |
| `/help` | Liste der Befehle |

Welche Nummern in einem Verbund üblich sind, legen dessen Betreiber fest.
