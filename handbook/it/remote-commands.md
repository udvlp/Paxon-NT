Le stazioni connesse comandano Paxon con righe che iniziano con `//`: richiedono informazioni sulla stazione, fanno suonare il campanello o
accedono a file condivisi. Quali comandi sono permessi si imposta in generale e per stazione.

## Esempi {#example}

```
//h                 elenco dei comandi permessi
//i                 informazioni sulla stazione
//ri                campanello sul tuo computer
//r report.txt      inviare un file
//q                 testo di commiato e disconnessione
```

Le risposte iniziano con `<Paxon>:`. Non si distingue tra maiuscole e minuscole, i comandi si possono abbreviare.

I comandi vengono eseguiti solo per stazioni del tipo **Terminale** e per quelle di tipo sconosciuto. Con BBS e digipeater restano senza
effetto, in modo che i messaggi letti non attivino comandi. Il tipo si stabilisce nel [database delle stazioni](page:stations#general).

## Elenco dei comandi {#commands}

| Comando | Forma breve | Effetto | Predefinito |
|---|---|---|---|
| `//help` | `//h` | elenca i comandi permessi | attivo |
| `//info` | `//i` | invia le informazioni sulla stazione | attivo |
| `//news` | `//ne` | invia le novità | attivo |
| `//name Anna` | `//n` | inserisce il nome nel database delle stazioni | attivo |
| `//echo testo` | `//e` | rimanda indietro il testo | attivo |
| `//rtt` | `//rt` | misura il tempo di andata e ritorno (RTT) | attivo |
| `//mheard` | `//mh` | mostra le ultime dieci stazioni ascoltate | attivo |
| `//time` | `//ti` | mostra data e ora, anche in UTC | attivo |
| `//uptime` | `//up` | mostra il tempo di attività del programma | attivo |
| `//ring` | `//ri` | fa suonare il campanello | attivo |
| `//version` | `//v` | mostra la versione del programma | attivo |
| `//comp on` | `//comp` | attiva la [compressione](page:remote-commands#compression) della connessione, `off` la disattiva | attivo |
| `//sid` | `//sid` | invia l’identificativo del programma (SID) | attivo |
| `//binmode` | `//bin` | mostra o sceglie il protocollo binario: `didadit`, `autobin` | attivo |
| `//quit` | `//q` | invia il testo di commiato e disconnette | attivo |
| `//disconnect` | `//dis` | disconnette senza testo di commiato | attivo |
| `//sys` | `//sys` | accesso come sysop, necessario per `//delete` | attivo |
| `//dir` | `//dir` | elenca la cartella condivisa | inattivo |
| `//cd cartella` | `//cd` | passa a una sottocartella | inattivo |
| `//read file` | `//r` | invia un file | inattivo |
| `//delete file` | `//del` | elimina un file, solo dopo `//sys` | inattivo |
| `//cstatus` | `//cs` | mostra le connessioni esistenti | inattivo |
| `//activity` | `//ac` | mostra il tempo trascorso dall’ultimo input | inattivo |

::: since 4.0.4074
Se hai stabilito tu la connessione, `//echo` mette `> ` davanti al testo, a meno che non cominci con `//`. Così un messaggio letto in una BBS
non riconosciuta non può attivarvi alcun comando.
:::

## Compressione {#compression}

Con `//comp on` anche tu chiedi alla stazione remota di comprimere da quel momento ogni frame I; Paxon comprime allo stesso modo i propri.
`//comp off` lo termina. Il metodo è quello di TNT e LinPac e con il testo risparmia circa un terzo.

## Permessi {#allow}

![La pagina «Remoto» delle impostazioni](scene:remote-commands)

*In generale*
:   **Strumenti › Impostazioni › Comandi remoti**

*Per stazione*
:   **Strumenti › Stazioni**, pagina **Comandi remoti**, con precedenza sull’impostazione generale. Una voce senza SSID può bloccare i
    comandi per tutti gli SSID, ma non permetterli.

I testi per `//info`, `//news` e `//quit` sono in **Strumenti › Impostazioni › Testi**.

## Accesso ai file {#files}

1. Stabilisci in **Strumenti › Impostazioni › File**, alla voce **Remoto**, la cartella condivisa. Predefinita è «Paxon» nella
   cartella dei documenti.
2. Permetti `dir`, `cd` e `read`, in generale o per singole stazioni.

L’accesso è limitato a questa cartella e alle sue sottocartelle.

## Accesso come sysop {#sysop}

`//delete` richiede un accesso con `//sys`. La password si inserisce nella voce della stazione che deve accedere:
[Password](page:passwords#add), **Tipo** **Sysop**, **Metodo** `MD5`. All’altro lato serve la stessa password.

A `//sys` Paxon invia una challenge di dieci cifre. L’altro lato risponde entro cinque righe con l’hash MD5 di cifre e password; Paxon lo
calcola da sé. Dopo tre tentativi falliti l’accesso è bloccato per questa connessione.

## Sicurezza {#security}

- AX.25 non autentica i nominativi. I permessi per stazione non proteggono quindi da un nominativo mittente falsificato.
- Challenge e risposta di `//sys` si possono leggere sul canale e consentono attacchi offline. Usa una password lunga che serva solo a
  questo.
- Se nella coda di trasmissione ci sono più di 100 frame, Paxon ignora altri comandi.
