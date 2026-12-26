Paxon usa i canali radio di un’installazione PC/FlexNet (FlexNet32 di DK7WJ) su Windows. Il layer 2 gira in FlexNet; altre applicazioni FlexNet
possono lavorare in parallelo.

Installare FlexNet solo per Paxon di norma non conviene, perché Paxon comanda [direttamente](page:choose-device#have) la maggior parte dei
modem e dei TNC.

## Dispositivi adatti {#hardware}

Tutti i dispositivi con un driver per FlexNet32. Ha senso per i modem che Paxon non supporta direttamente:

| Dispositivo | Driver FlexNet |
|---|---|
| Modem BayCom sulla porta seriale, 1200 baud | `SER12` |
| Modem BayCom sulla porta parallela, 9600 baud | `PAR96` |
| Scheda USCC e adattatore EPP di BayCom | `USCC`, `EPP` |
| Modem YAM | `YAM` |

Questi driver accedono direttamente all’hardware e di solito non funzionano con adattatori USB. Se funzionino ancora su un Windows attuale va
verificato caso per caso.

## Requisiti {#needs}

- Windows; su Linux e macOS il tipo di dispositivo non è disponibile,
- FlexNet32 con almeno un canale configurato. Non fa parte di Paxon.

## Configurazione {#setup}

1. Controlla in FlexNet che i canali funzionino.
2. Scegli **Strumenti › Impostazioni › Dispositivi**, fai clic su **Aggiungi** e scegli `PC/FlexNet`.
3. Fai clic su **OK** e poi su **Applica**.
4. Conferma la richiesta del Controllo dell’account utente per `paxon-flexnet.exe`.

Il kernel di FlexNet si può caricare solo con diritti di amministratore. Li riceve soltanto il programma ausiliario, non Paxon.

## Verifica {#check}

Le **Proprietà** mostrano la versione di FlexNet e in **Canali** i canali radio offerti anche dalla finestra di dialogo **Connetti**.

Se FlexNet gestisce link propri verso digipeater, si occupa del routing verso destinazioni lontane. Scegli per questo il canale senza numero.

## Impostazioni {#settings}

Tranne il [nome](page:devices#name), tutti i parametri si impostano in FlexNet. La pagina **AX.25** non c’è,
l’[ispettore del collegamento](page:ax25#inspector) mostra solo una parte dei valori.

## Risoluzione dei problemi {#trouble}

«DLL non trovata»
:   `flxapi32.dll` manca nella cartella di FlexNet. Reinstalla FlexNet, oppure imposta la variabile d’ambiente `flexnet` sulla sua cartella
    e riavvia Paxon.

«FlexNet richiede i diritti di amministratore; la richiesta è stata rifiutata»
:   Disattiva il dispositivo in **Dispositivi**, fai clic su **Applica**, riattivalo e fai di nuovo clic su **Applica**.

«Programma ausiliario FlexNet non trovato»
:   `paxon-flexnet.exe` manca nella cartella del programma. Reinstalla Paxon.

«FlexNet è disponibile solo su Windows»
:   Usa uno degli [altri tipi di dispositivo](page:choose-device#have).

L’elenco **Canali** è vuoto
:   In FlexNet non è configurato alcun canale.
