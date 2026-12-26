Il monitor mostra tutti i frame AX.25 trasmessi e ricevuti sui canali radio. È in fondo alla finestra; `F12` o **Monitor** nella barra dei
canali lo mostra a grandezza piena.

![Il monitor, sotto le stazioni ascoltate](scene:monitor)

## Struttura di una riga {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Parte | Significato |
|---|---|
| `000` | canale radio: `0` è il numero del [dispositivo](page:devices#order), `00` la porta su di esso |
| `DL2ABC-7 > DB0ABC` | origine e destinazione |
| `v DB0XYZ*` | percorso di digipeater; `*` segna i digipeater che hanno già ripetuto il frame (bit H) |
| `I21` | tipo di frame con N(R) e N(S), qui N(R) = 2 e N(S) = 1; con `RR`, `RNR`, `REJ` e `SREJ` solo N(R) |
| `^` | command/response e poll/final, vedi sotto |

| Carattere | C/R | P/F |
|---|---|---|
| `^` | command | 0 |
| `+` | command | 1 (poll) |
| `v` | response | 0 |
| `-` | response | 1 (final) |

Il contenuto è in verde sotto l’intestazione. I frame ricevuti sono blu, quelli trasmessi rossi.

## Tipi di frame {#types}

| Tipo | Funzione |
|---|---|
| `SABM`, `SABME` | richiesta di connessione con modulo 8 (AX.25 2.0) o modulo 128 (AX.25 2.2) |
| `UA` | conferma di `SABM`, `SABME` e `DISC` |
| `DM` | connessione rifiutata, oppure non esiste alcuna connessione |
| `DISC` | disconnessione |
| `I` | frame informativo, numerato e soggetto a conferma |
| `RR` | pronto a ricevere, conferma tutti i frame fino a N(R) - 1 |
| `RNR` | come `RR`, ma non pronto a ricevere |
| `REJ` | richiede di nuovo tutti i frame da N(R) in poi |
| `SREJ` | richiede di nuovo solo il frame N(R) (AX.25 2.2) |
| `FRMR` | errore di protocollo |
| `XID`, `TEST` | negoziazione dei parametri, prova della tratta |
| `UI` | datagramma senza connessione né conferma: beacon, APRS |

`REJ` frequenti e frame I trasmessi più volte con lo stesso N(S) indicano errori di trasmissione o collisioni. Se un `SABM` resta senza
risposta, la stazione remota non ti riceve oppure tu non ricevi la sua risposta.

I frame con un layer 3 diverso dal testo sono contrassegnati alla fine, per esempio con `NET/ROM`, `FLEXNET` o `IP`. Ciò che i nodi NET/ROM e
FlexNet si comunicano viene mostrato in forma leggibile, i [frame APRS](page:beacon-aprs#others) vengono decodificati.

## Filtri {#filter}

In **Strumenti › Impostazioni › Monitor** si possono nascondere tipi di frame e contenuti, per esempio con **Stato** tutti i frame senza dati
utente. L’anteprima accanto mostra l’effetto.

**Solo nominativi**
:   Frame da o verso questi nominativi, separati da spazi. `DG1*` sta per tutti i nominativi che iniziano così; senza SSID si intendono
    tutti gli SSID.

**Solo canale**
:   Frame di un solo canale radio. **Tutti i canali** toglie la limitazione.

Un filtro attivo è indicato nella barra di stato del monitor.

## Registrazione {#record}

**File › Registra il monitor** scrive tutti i frame, senza filtri e con data e ora, in un file (pcapng) per
[Wireshark](https://www.wireshark.org/). Lo stesso comando termina la registrazione.

Il testo visualizzato si salva con **File › Salva** quando è selezionato il monitor.

::: warning
Le registrazioni contengono anche il traffico di altre stazioni. Cedile solo in modo mirato, per esempio a un sysop per cercare un errore.
:::
