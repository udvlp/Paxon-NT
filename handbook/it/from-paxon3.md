Paxon NT sostituisce Paxon 3 e si può installare accanto a esso. Al primo avvio su Windows ne riprende le impostazioni e il database delle
stazioni.

## Dati ripresi {#taken}

- nominativi propri, canali, visualizzazione, colori e filtri del monitor,
- dispositivi con i loro parametri,
- cartelle, testi, comandi remoti e suoni,
- database delle stazioni con nomi, password e note,
- posizioni delle finestre e ultime stazioni chiamate.

La ripresa avviene una sola volta; Paxon 3 resta invariato. Le modifiche fatte lì in seguito non vengono più trasferite. I due programmi non
possono occupare contemporaneamente la stessa porta seriale.

## Trasferimento su un altro computer {#other-system}

1. Installa Paxon NT sul vecchio computer e avvialo una volta, in modo che riprenda i dati di Paxon 3.
2. Crea un backup, password comprese, con **File › Backup**.
3. Ripristinalo sul nuovo computer, vedi [Backup e trasferimento](page:backup).

Controlla poi le porte seriali in **Strumenti › Impostazioni › Dispositivi**: su Linux `COM3` diventa per esempio `/dev/ttyUSB0`.

Se Paxon NT non funziona sul vecchio computer, esporta con `regedit` la chiave `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` come
`paxon3.reg` e importala sul nuovo computer con `paxon --import-reg paxon3.reg`, su Windows con il percorso completo
`"C:\Program Files\Paxon\paxon.exe"`. Il database delle stazioni non è contenuto in questa esportazione.

## Differenze {#different}

| Paxon 3 | Paxon NT |
|---|---|
| solo Windows | Linux, macOS e Windows |
| scheda audio solo con un programma aggiuntivo | [soundmodem](page:soundmodem) integrato con FX.25 e IL2P |
| impostazioni nel registro di sistema | file TOML, vedi [Cartelle e file](page:reference#files) |
| font bitmap in dimensioni fisse | font scalabile dal 75 al 300 %, font bitmap ancora disponibile |
| Windows-1252 | anche UTF-8, impostabile per connessione |

Sono inoltre nuovi l’[elenco delle stazioni ascoltate](page:heard-follow), la lettura delle connessioni altrui,
[beacon e APRS](page:beacon-aprs), l’[ispettore del collegamento](page:ax25#inspector), la riduzione delle immagini durante
l’[invio](page:send-files) e YAPP.

::: tip
Per avere il font bitmap di Paxon 3, togli il segno di spunta da **Font moderno** in **Strumenti › Impostazioni › Schermo**.
:::
