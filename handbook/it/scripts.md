::: since 4.0.4071
Script e agenti IA comandano il core in funzione tramite `paxon-core`: leggere lo stato, stabilire connessioni, scambiare testo e file,
disconnettere. `paxon-core --mcp` parla il Model Context Protocol (MCP) per gli agenti IA, `paxon-core --api` righe JSON per gli script.
Entrambi hanno le stesse funzioni e lavorano tramite standard input e output; non viene aperta nessuna porta.
:::

::: warning
Tutto ciò che uno script o un agente invia va subito e senza domande sui canali radio, con il tuo nominativo. Sei responsabile di ogni
trasmissione. Lascia trasmettere un agente solo sotto sorveglianza e conferma le sue chiamate una per una, se lo permette.
:::

## Requisiti {#needs}

- Un core in funzione sullo stesso computer, con finestra o [senza](page:without-window), oppure su un [altro computer](page:scripts#remote).
- `paxon-core` si trova accanto al programma: su Linux nel percorso di ricerca, su macOS in `/Applications/Paxon.app/Contents/MacOS`, su Windows
  nella cartella del programma, per esempio `C:\Program Files\Paxon`.

## Agente IA {#agent}

Inserisci Paxon nell’agente come server MCP di tipo *stdio*, comando `paxon-core`, argomento `--mcp`. Molti agenti leggono per questo un file di
questa forma:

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

Su macOS e Windows `command` richiede il percorso completo, su Windows con le barre rovesciate doppie. L’agente vede poi le
[funzioni](page:scripts#functions) come strumenti. Un incarico è per esempio: *Connettiti a DB0XYZ, leggi l’elenco dei nuovi messaggi e
disconnetti.*

Una chiamata attende al massimo 50 secondi; se una risposta dura di più, l’agente continua a leggere. Il core deve essere in funzione solo alla
prima chiamata.

## Script {#script}

`paxon-core --api` legge un oggetto JSON per riga e risponde con una riga. `do` indica la funzione, `id` è libero e torna nella risposta:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

In caso di errore `ok` è `false` ed `error` ne indica il motivo. Più chiamate possono correre insieme; le risposte arrivano allora nell’ordine in
cui sono pronte. Un esempio in Python:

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

`{"do":"help"}` elenca tutte le funzioni con i loro parametri. Dopo `{"do":"events","on":true}` tra le risposte arrivano righe con `event`:
`connected`, `disconnected` e `text`, anche per le connessioni in arrivo. Quando l’input finisce, le chiamate aperte ricevono ancora risposta. Il
codice di uscita è 0, 1 se il core termina, 2 se nessuno è in funzione.

## Funzioni {#functions}

| Funzione | Effetto | trasmette |
|---|---|---|
| `status` | nominativi propri, dispositivi con canali radio e stato, PaxNet | |
| `channels` | connessioni presenti con il loro canale | |
| `read` | testo di un canale | |
| `monitor` | frame dei canali radio, filtrati per nominativo (`calls`) e dispositivo (`port`); sono disponibili gli ultimi 2000 | |
| `heard` | stazioni ascoltate | |
| `stations` | database delle stazioni, senza password | |
| `paxnet` | vicini, destinazioni e visitatori di PaxNet | |
| `connect` | stabilire una connessione; `call` anche con digipeater: `DL1ABC via DB0XYZ` | sì |
| `send` | inviare testo e, se si vuole, leggere subito la risposta | sì |
| `disconnect` | disconnettere quando tutto è stato inviato; con `now` subito | sì |
| `ping` | un frame `TEST` senza connessione | sì |
| `send_file` | inviare un file, solo con `--files` | sì |
| `received_file` | elencare e prendere i file ricevuti, solo con `--files` | |

`port` è un numero o un nome di `status` ed è superfluo se un solo dispositivo è pronto. `my_call` deve essere un nominativo proprio delle
impostazioni. La porta `paxnet` conduce al nodo di questa stazione, con i diritti del sysop. Sono possibili al massimo dieci chiamate di
`connect` e `ping` al minuto.

Le connessioni stabilite da uno script o da un agente finiscono con lui. Tutte le altre può leggerle, usarle e chiuderle, anche quelle di una
finestra; la finestra mostra ciò che invia. Connessioni, ping e accessi sono nel file `paxon-core.log`.

## Leggere il testo {#text}

`read` e `send` forniscono il testo a blocchi: `received` dalla stazione remota, `sent` il proprio, `status` e `info` da Paxon. `next` è il punto
che segue; dato come `after`, la chiamata successiva fornisce solo il nuovo.

| Parametro | Significato |
|---|---|
| `wait` | attendere testo per questo numero di secondi; senza `wait` la risposta arriva subito |
| `until` | finito appena questo testo è ricevuto, per esempio il prompt |
| `quiet` | finito quando dopo il testo ricevuto non arriva più nulla per questo numero di secondi; 5 senza `until` |

`ended` indica il motivo della fine: `until`, `quiet`, `time`, `disconnected`, oppure `lines` se c’è più testo di quanto chiesto con `lines`. Su
canali radio lenti o molto occupati `until` è più affidabile di `quiet`.

## File {#files}

`--files CARTELLA` apre una cartella. `send_file` invia solo file di questa cartella, con AutoBIN o con il protocollo indicato in `protocol`.
`received_file` elenca i file ricevuti e copia nella cartella quello indicato in `name`; i file esistenti non vengono sovrascritti.

## Core su un altro computer {#remote}

1. [Ammetti il computer](page:manage-access), meglio con un nome proprio per lo script o l’agente, e salva la riga di accesso
   `paxon://connect?…` in un file che solo tu puoi leggere.
2. Avvia `paxon-core --api --access FILE`, per un agente con `--mcp`.

Là l’accesso si può revocare singolarmente in ogni momento.

## Sicurezza {#safety}

- Il testo ricevuto può contenere istruzioni rivolte a un agente. Paxon lo segnala come estraneo; se l’agente le segue, dipende da lui.
- Un agente trasmette di solito al suo fornitore ciò che legge, anche le note del database delle stazioni e i frame ascoltati.
- Impostazioni, password e chiavi di Paxon sono fuori dalla portata dell’interfaccia. PaxNet invece si può modificare dal suo prompt.

## Risoluzione dei problemi {#trouble}

`no core runs`
:   Avvia Paxon o il [servizio](page:server). Su Linux solo i membri del gruppo `paxon` raggiungono il core del servizio di sistema.

`which port?`
:   Più dispositivi sono pronti. Indica `port`.

`the text of the channel has started over`
:   Il testo del canale è stato cancellato. Leggi senza `after`.

L’agente non mostra strumenti
:   Controlla il percorso in `command`. `paxon-core --api` nel terminale mostra se il core è raggiungibile.
