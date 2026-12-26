Paxon riconosce l’inizio di un trasferimento dall’intestazione del protocollo e salva il file nella cartella di ricezione.

## Avanzamento {#progress}

La barra di stato mostra barra di avanzamento, nome del file e dimensione:

![Un file in arrivo: 42 per cento](scene:transfer#marks)

La barra (1) si riferisce al canale selezionato; i trasferimenti su altri canali proseguono indipendentemente. Alla fine Paxon riproduce un
suono e indica nella console dove si trova il file. **Interrompi** nella barra dei comandi termina la ricezione.

## Cartella di ricezione {#folder}

La cartella si imposta in **Strumenti › Impostazioni › File** alla voce **Ricezione**; predefinita è la cartella dei download. I file esistenti
non vengono sovrascritti; uno con lo stesso nome diventa per esempio `Antenna (1).jpg`.

## Ricezione automatica {#automatic}

Vengono riconosciuti Didadit, YAPP, AutoBin, 7Plus e GoText. Nella stessa pagina si stabilisce quando la ricezione si avvia:

| Impostazione | Significato |
|---|---|
| **sempre** | con ogni stazione |
| **non da BBS/nodo** | solo con i terminali, non con BBS e digipeater |
| **mai** | la ricezione non si avvia |

È determinante il tipo di stazione, riconosciuto da Paxon o stabilito da te nel [database delle stazioni](page:stations#general).

## Ripresa dopo un’interruzione {#resume}

I file incompleti di Didadit e YAPP vengono conservati per 30 giorni. Se lo stesso file viene inviato di nuovo, il trasferimento riprende dal
punto di interruzione; con YAPP l’altro lato deve supportarlo. AutoBin ricomincia sempre dall’inizio.

## File divisi {#parts}

Paxon riunisce i file divisi appena sono presenti tutte le parti. Lo stesso vale per 7Plus, compresa la
[correzione errori](page:seven-plus#damaged).

## Risoluzione dei problemi {#trouble}

Nella console compaiono dati binari
:   La ricezione non è stata avviata. Controlla **Ricezione automatica** e il tipo di stazione, poi fatti inviare di nuovo il file.

Il trasferimento si blocca
:   Controlla la tratta nel [monitor](page:monitor) o nell’[ispettore del collegamento](page:ax25#inspector). `REJ` frequenti e frame I
    ripetuti indicano errori di trasmissione o collisioni.

::: warning
I checksum proteggono il trasferimento, non il contenuto. Apri programmi e documenti solo se provengono da una fonte affidabile.
:::
