::: since 4.0.4071
Skripte und KI-Agenten bedienen den laufenden Core über `paxon-core`: Zustand lesen, Verbindungen aufbauen, Text und Dateien austauschen,
trennen. `paxon-core --mcp` spricht das Model Context Protocol (MCP) für KI-Agenten, `paxon-core --api` JSON-Zeilen für Skripte. Beide haben
dieselben Funktionen und arbeiten über Standardein- und -ausgabe, ein Port wird nicht geöffnet.
:::

::: warning
Alles, was ein Skript oder Agent sendet, geht sofort und ohne Rückfrage unter deinem Rufzeichen auf die Funkkanäle. Verantwortlich für jede
Aussendung bist du. Lass einen Agenten nur unter Aufsicht senden und seine Aufrufe einzeln bestätigen, wenn er das anbietet.
:::

## Voraussetzungen {#needs}

- Ein laufender Core auf demselben Rechner, mit Fenster oder [ohne](page:without-window), oder auf einem [anderen Rechner](page:scripts#remote).
- `paxon-core` steht neben dem Programm: unter Linux im Suchpfad, unter macOS in `/Applications/Paxon.app/Contents/MacOS`, unter Windows im
  Programmordner, zum Beispiel `C:\Program Files\Paxon`.

## KI-Agent {#agent}

Trag Paxon beim Agenten als MCP-Server vom Typ *stdio* ein, Befehl `paxon-core`, Argument `--mcp`. Viele Agenten lesen dafür eine Datei
dieser Form:

```
{
  "mcpServers": {
    "paxon": {
      "command": "paxon-core",
      "args": ["--mcp"]
    }
  }
}
```

Unter macOS und Windows gehört der vollständige Pfad in `command`, unter Windows mit doppelten Backslashes. Der Agent sieht danach die
[Funktionen](page:scripts#functions) als Werkzeuge. Ein Auftrag lautet zum Beispiel: *Verbinde dich mit DB0XYZ, lies die Liste der neuen
Nachrichten und trenne wieder.*

Ein Aufruf wartet höchstens 50 Sekunden; dauert eine Antwort länger, liest der Agent weiter. Der Core muss erst beim ersten Aufruf laufen.

## Skript {#script}

`paxon-core --api` liest je Zeile ein JSON-Objekt und antwortet mit einer Zeile. `do` nennt die Funktion, `id` ist frei wählbar und steht in
der Antwort:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

Bei einem Fehler ist `ok` gleich `false` und `error` nennt den Grund. Mehrere Aufrufe dürfen gleichzeitig laufen; die Antworten kommen dann
in der Reihenfolge ihrer Fertigstellung. Ein Beispiel in Python:

```
import json, subprocess

paxon = subprocess.Popen(["paxon-core", "--api"], encoding="utf-8",
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def do(name, **args):
    print(json.dumps({"do": name, **args}), file=paxon.stdin, flush=True)
    answer = json.loads(paxon.stdout.readline())
    if not answer["ok"]:
        raise RuntimeError(answer["error"])
    return answer

c = do("connect", call="DB0XYZ")
do("read", channel=c["channel"], after=c["next"], until="=>", wait=60)
r = do("send", channel=c["channel"], text="L 10", until="=>", wait=120)
print("".join(b["text"] for b in r["text"] if b["kind"] == "received"))
do("disconnect", channel=c["channel"])
```

`{"do":"help"}` listet alle Funktionen mit ihren Parametern. Nach `{"do":"events","on":true}` kommen zwischen den Antworten Zeilen mit `event`:
`connected`, `disconnected` und `text`, auch für ankommende Verbindungen. Endet die Eingabe, werden offene Aufrufe noch beantwortet. Der
Exit-Code ist 0, 1 wenn der Core endet, 2 wenn keiner läuft.

## Funktionen {#functions}

| Funktion | Wirkung | sendet |
|---|---|---|
| `status` | eigene Rufzeichen, Geräte mit Funkkanälen und Zustand, PaxNet | |
| `channels` | bestehende Verbindungen mit Kanal | |
| `read` | Text eines Kanals | |
| `monitor` | Frames der Funkkanäle, gefiltert nach Rufzeichen (`calls`) und Gerät (`port`); die letzten 2000 stehen bereit | |
| `heard` | gehörte Stationen | |
| `stations` | Stationsdatenbank ohne Passwörter | |
| `paxnet` | Nachbarn, Ziele und Besucher von PaxNet | |
| `connect` | Verbindung aufbauen; `call` auch mit Digipeatern: `DL1ABC via DB0XYZ` | ja |
| `send` | Text senden, auf Wunsch gleich die Antwort lesen | ja |
| `disconnect` | trennen, sobald alles gesendet ist; mit `now` sofort | ja |
| `ping` | ein `TEST`-Frame ohne Verbindung | ja |
| `send_file` | Datei senden, nur mit `--files` | ja |
| `received_file` | empfangene Dateien auflisten und holen, nur mit `--files` | |

`port` ist Nummer oder Name aus `status` und entfällt, wenn nur ein Gerät bereit ist. `my_call` muss ein eigenes Rufzeichen aus den
Einstellungen sein. Der Port `paxnet` führt zum eigenen Knoten, mit den Rechten des Sysops. Je Minute sind höchstens zehn Aufrufe von `connect`
und `ping` möglich.

Verbindungen, die ein Skript oder Agent aufgebaut hat, enden mit ihm. Alle anderen kann er lesen, benutzen und trennen, auch die eines
Fensters; das Fenster zeigt mit, was er sendet. Aufbau, Ping und Anmeldung stehen in der Datei `paxon-core.log`.

## Text lesen {#text}

`read` und `send` liefern den Text in Blöcken: `received` von der Gegenstation, `sent` der eigene, `status` und `info` von Paxon. `next` ist
die Stelle dahinter; als `after` übergeben, liefert der nächste Aufruf nur Neues.

| Parameter | Bedeutung |
|---|---|
| `wait` | so viele Sekunden auf Text warten; ohne `wait` kommt die Antwort sofort |
| `until` | fertig, sobald dieser Text empfangen ist, etwa der Prompt |
| `quiet` | fertig, wenn nach empfangenem Text so viele Sekunden nichts mehr kommt; ohne `until` 5 |

`ended` nennt den Grund für das Ende: `until`, `quiet`, `time`, `disconnected` oder `lines`, wenn mehr Text vorliegt als mit `lines` verlangt.
Auf langsamen oder stark belegten Funkkanälen ist `until` zuverlässiger als `quiet`.

## Dateien {#files}

`--files ORDNER` gibt einen Ordner frei. `send_file` sendet nur Dateien aus diesem Ordner, mit AutoBIN oder dem in `protocol` genannten
Protokoll. `received_file` listet empfangene Dateien und kopiert die in `name` genannte in den Ordner; vorhandene Dateien werden nicht
überschrieben.

## Core auf einem anderen Rechner {#remote}

1. [Lass den Rechner zu](page:manage-access), am besten mit einem eigenen Namen für Skript oder Agent, und speichere die Zugangszeile
   `paxon://connect?…` in einer Datei, die nur du lesen kannst.
2. Starte `paxon-core --api --access DATEI`, für einen Agenten mit `--mcp`.

Der Zugang lässt sich dort jederzeit einzeln widerrufen.

## Sicherheit {#safety}

- Empfangener Text kann Anweisungen enthalten, die sich an einen Agenten richten. Paxon kennzeichnet ihn als fremd; ob der Agent sie befolgt,
  liegt an ihm.
- Ein Agent überträgt, was er liest, in der Regel an seinen Anbieter, auch Notizen der Stationsdatenbank und mitgelesene Frames.
- Einstellungen, Passwörter und Schlüssel von Paxon sind über die Schnittstelle nicht erreichbar. PaxNet lässt sich dagegen über seinen Prompt ändern.

## Fehlersuche {#trouble}

`no core runs`
:   Starte Paxon oder den [Dienst](page:server). Den Core des systemweiten Dienstes erreichen unter Linux nur Mitglieder der Gruppe `paxon`.

`which port?`
:   Mehrere Geräte sind bereit. Gib `port` an.

`the text of the channel has started over`
:   Der Text des Kanals wurde gelöscht. Lies ohne `after`.

Der Agent zeigt keine Werkzeuge
:   Prüfe den Pfad in `command`. `paxon-core --api` im Terminal zeigt, ob der Core erreichbar ist.
