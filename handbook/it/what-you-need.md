Il packet radio trasmette dati secondo il protocollo AX.25. In una connessione il layer 2 protegge la tratta: la stazione remota conferma
ogni frame I e i frame mancanti vengono ripetuti. Senza connessione si trasmettono frame UI, per esempio per i beacon e l’APRS; questi non
vengono confermati.

![Dal computer, attraverso la radio, al digipeater e alla BBS](drawing:station)

## Nominativo {#licence}

Ogni frame porta il nominativo del mittente. Un nominativo valido è necessario anche via [AXUDP](page:axudp), perché la stazione remota può
inoltrare la connessione su un canale radio.

La sola ricezione è possibile anche senza nominativo inserito; il [monitor](page:monitor) mostra tutti i frame sul canale.

## Computer {#computer}

Paxon funziona su Linux, su macOS dalla versione 11 e su Windows da Windows 7 SP1, anche su un Raspberry Pi. Non serve una potenza di
calcolo particolare, nemmeno per il soundmodem. Su Linux la finestra richiede X11 o Wayland.

## Collegamento al canale radio {#device}

*Scheda audio*
:   Paxon modula e demodula da sé: AFSK a 300 e 1200 bit/s, FSK secondo G3RUH a 9600 bit/s. Serve un collegamento audio con PTT,
    attraverso un’interfaccia o la scheda audio USB del ricetrasmettitore.

*TNC*
:   Modem e HDLC si trovano nel TNC. Sono supportati tra gli altri KISS, 6PACK e hostmode.

*IP*
:   AXUDP trasporta i frame AX.25 via Internet o HAMNET verso un digipeater, senza una radio propria.

Quale tipo di dispositivo corrisponde a quale hardware è indicato in [Scelta del dispositivo](page:choose-device).

## Stazione remota {#other-station}

Per la prima connessione ti serve un digipeater o una BBS a portata radio, con frequenza, shift e velocità dati. Sui 2 m è usuale l’AFSK a
1200 bit/s, sui 70 cm anche l’FSK a 9600 bit/s.
