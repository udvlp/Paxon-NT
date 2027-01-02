::: since 4.0.4071
Scripts en AI-agenten bedienen de draaiende core via `paxon-core`: de status lezen, verbindingen opbouwen, tekst en bestanden uitwisselen,
verbreken. `paxon-core --mcp` spreekt het Model Context Protocol (MCP) voor AI-agenten, `paxon-core --api` JSON-regels voor scripts. Beide
hebben dezelfde functies en werken via de standaardinvoer en -uitvoer; er wordt geen poort geopend.
:::

::: warning
Alles wat een script of agent zendt, gaat meteen en zonder vraag onder je roepnaam de radiokanalen op. Jij bent verantwoordelijk voor elke
uitzending. Laat een agent alleen onder toezicht zenden en bevestig zijn aanroepen één voor één als hij dat aanbiedt.
:::

## Vereisten {#needs}

- Een draaiende core op dezelfde computer, met venster of [zonder](page:without-window), of op een [andere computer](page:scripts#remote).
- `paxon-core` staat naast het programma: onder Linux in het zoekpad, onder macOS in `/Applications/Paxon.app/Contents/MacOS`, onder Windows in
  de programmamap, bijvoorbeeld `C:\Program Files\Paxon`.

## AI-agent {#agent}

Voer Paxon bij de agent in als MCP-server van het type *stdio*, opdracht `paxon-core`, argument `--mcp`. Veel agenten lezen daarvoor een bestand
van deze vorm:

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

Onder macOS en Windows hoort het volledige pad in `command`, onder Windows met dubbele backslashes. De agent ziet daarna de
[functies](page:scripts#functions) als gereedschap. Een opdracht luidt bijvoorbeeld: *Verbind met DB0XYZ, lees de lijst van de nieuwe berichten
en verbreek weer.*

Een aanroep wacht hoogstens 50 seconden; duurt een antwoord langer, dan leest de agent verder. De core hoeft pas bij de eerste aanroep te
draaien.

## Script {#script}

`paxon-core --api` leest per regel een JSON-object en antwoordt met een regel. `do` noemt de functie, `id` is vrij te kiezen en staat in het
antwoord:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

Bij een fout is `ok` gelijk aan `false` en noemt `error` de reden. Er mogen meerdere aanroepen tegelijk lopen; de antwoorden komen dan in de
volgorde waarin ze klaar zijn. Een voorbeeld in Python:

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

`{"do":"help"}` toont alle functies met hun parameters. Na `{"do":"events","on":true}` komen tussen de antwoorden regels met `event`:
`connected`, `disconnected` en `text`, ook voor inkomende verbindingen. Eindigt de invoer, dan worden open aanroepen nog beantwoord. De exitcode
is 0, 1 als de core eindigt, 2 als er geen draait.

## Functies {#functions}

| Functie | Werking | zendt |
|---|---|---|
| `status` | eigen roepnamen, apparaten met radiokanalen en status, PaxNet | |
| `channels` | bestaande verbindingen met hun kanaal | |
| `read` | tekst van een kanaal | |
| `monitor` | frames van de radiokanalen, gefilterd op roepnaam (`calls`) en apparaat (`port`); de laatste 2000 zijn beschikbaar | |
| `heard` | gehoorde stations | |
| `stations` | stationsdatabase zonder wachtwoorden | |
| `paxnet` | buren, bestemmingen en bezoekers van PaxNet | |
| `connect` | verbinding opbouwen; `call` ook met digipeaters: `DL1ABC via DB0XYZ` | ja |
| `send` | tekst zenden en desgewenst meteen het antwoord lezen | ja |
| `disconnect` | verbreken zodra alles verzonden is; met `now` meteen | ja |
| `ping` | een `TEST`-frame zonder verbinding | ja |
| `send_file` | bestand zenden, alleen met `--files` | ja |
| `received_file` | ontvangen bestanden tonen en ophalen, alleen met `--files` | |

`port` is een nummer of naam uit `status` en kan vervallen als er maar één apparaat gereed is. `my_call` moet een eigen roepnaam uit de
instellingen zijn. De poort `paxnet` leidt naar de eigen node, met de rechten van de sysop. Per minuut zijn hoogstens tien aanroepen van
`connect` en `ping` mogelijk.

Verbindingen die een script of agent heeft opgebouwd, eindigen met hem. Alle andere kan hij lezen, gebruiken en verbreken, ook die van een
venster; het venster toont mee wat hij zendt. Verbindingen, pings en aanmeldingen staan in het bestand `paxon-core.log`.

## Tekst lezen {#text}

`read` en `send` leveren de tekst in blokken: `received` van het andere station, `sent` je eigen, `status` en `info` van Paxon. `next` is de plek
daarachter; doorgegeven als `after` levert de volgende aanroep alleen wat nieuw is.

| Parameter | Betekenis |
|---|---|
| `wait` | zoveel seconden op tekst wachten; zonder `wait` komt het antwoord meteen |
| `until` | klaar zodra deze tekst ontvangen is, bijvoorbeeld de prompt |
| `quiet` | klaar als er na ontvangen tekst zoveel seconden niets meer komt; zonder `until` 5 |

`ended` noemt de reden van het einde: `until`, `quiet`, `time`, `disconnected`, of `lines` als er meer tekst is dan met `lines` gevraagd. Op
langzame of drukbezette radiokanalen is `until` betrouwbaarder dan `quiet`.

## Bestanden {#files}

`--files MAP` geeft een map vrij. `send_file` zendt alleen bestanden uit deze map, met AutoBIN of het in `protocol` genoemde protocol.
`received_file` toont ontvangen bestanden en kopieert het in `name` genoemde naar de map; bestaande bestanden worden niet overschreven.

## Core op een andere computer {#remote}

1. [Laat de computer toe](page:manage-access), het best met een eigen naam voor het script of de agent, en bewaar de toegangsregel
   `paxon://connect?…` in een bestand dat alleen jij kunt lezen.
2. Start `paxon-core --api --access BESTAND`, voor een agent met `--mcp`.

De toegang is daar op elk moment afzonderlijk in te trekken.

## Veiligheid {#safety}

- Ontvangen tekst kan aanwijzingen bevatten die aan een agent gericht zijn. Paxon markeert die tekst als vreemd; of de agent ze opvolgt, ligt
  aan hem.
- Een agent geeft wat hij leest in de regel door aan zijn aanbieder, ook notities uit de stationsdatabase en meegelezen frames.
- Instellingen, wachtwoorden en sleutels van Paxon zijn via de interface niet bereikbaar. PaxNet is daarentegen via zijn prompt te wijzigen.

## Problemen oplossen {#trouble}

`no core runs`
:   Start Paxon of de [dienst](page:server). Onder Linux bereiken alleen leden van de groep `paxon` de core van de systeemdienst.

`which port?`
:   Er zijn meerdere apparaten gereed. Geef `port` op.

`the text of the channel has started over`
:   De tekst van het kanaal is gewist. Lees zonder `after`.

De agent toont geen gereedschap
:   Controleer het pad in `command`. `paxon-core --api` in de terminal toont of de core bereikbaar is.
