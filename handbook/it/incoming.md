Paxon accetta connessioni verso tutti i nominativi propri. Questa pagina descrive lo svolgimento, il filtro per nominativo e il benvenuto.

## Svolgimento {#what-happens}

Una connessione in entrata occupa il primo canale libero. Paxon riproduce il suono impostato, mostra una notifica se è in background e invia
il benvenuto.

Se nessun canale è libero, Paxon lo comunica al chiamante e si disconnette. Anche le connessioni in uscita richiedono un canale libero; il
numero dei canali si imposta in **Strumenti › Impostazioni › Generale**.

## Accettare, ignorare, rifiutare {#firewall}

Nella stessa pagina, **Connessioni in entrata** nella sezione **Firewall** stabilisce il comportamento generale:

![La pagina «Generale» delle impostazioni](scene:incoming)

| Impostazione | Comportamento |
|---|---|
| **accetta** | la connessione viene accettata (predefinito) |
| **ignora** | nessuna risposta; il chiamante va in timeout |
| **rifiuta** | risposta con `DM`, il chiamante riceve «Occupato» |

Il filtro agisce solo sul nominativo, indipendentemente dal firewall del sistema operativo.

## Eccezioni per singole stazioni {#per-station}

Una voce nel database delle stazioni ha la precedenza sull’impostazione generale.

1. Scegli in **Strumenti › Stazioni** la stazione o creala con **Aggiungi**.
2. Attiva nella pagina **Generale** l’opzione **Firewall**.
3. Scegli sotto il comportamento.

Una voce senza SSID vale per tutti gli SSID che non hanno una voce propria. Così si può per esempio rifiutare in generale e permettere
l’accesso solo a stazioni scelte.

## Benvenuto {#greeting}

Il testo **Benvenuto** in **Strumenti › Impostazioni › Testi** viene inviato dopo la connessione. `%n` sta per il nome preso dal
[database delle stazioni](page:stations) o, in mancanza, per il nominativo.

```
Hello %n, this is Anna in Example Town, JO40. Ring me with //ring
```

**Benvenuto (assente)** viene inviato finché Paxon è in background e non è collegata alcuna finestra, nemmeno su un altro computer, né alcun
Paxon Remote. Se il testo è vuoto, anche in questo caso vale il benvenuto normale.

## Comandi remoti {#remote}

Con comandi come `//help` o `//ring` il chiamante può richiedere informazioni o chiamarti al computer. Quali comandi sono permessi è indicato
in [Comandi remoti](page:remote-commands).

::: tip
Un suono proprio per una determinata stazione si imposta in **Strumenti › Stazioni**, pagina **Suoni**.
:::
