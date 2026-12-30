Un backup riunisce in un file impostazioni, database delle stazioni, suoni e chiavi PGP delle stazioni. Si può ripristinare su ogni sistema
operativo supportato.

## Creare un backup {#make}

![La finestra di dialogo «Backup»](scene:backup)

1. Scegli **File › Backup**.
2. Stabilisci che cos’altro includere:
    - **Includi i testi dei canali**: contenuto delle console.
    - **Includi password e chiavi, cifrate**: richiede una password per il backup. Senza questa password vanno persi solo i dati di accesso,
      il resto del contenuto rimane leggibile.
3. Fai clic su **Esegui backup** e scegli dove salvarlo.

Senza la seconda opzione il backup non contiene password.

::: since 4.0.4069
Con la BBS integrata compare anche **Includi i messaggi della BBS**. I messaggi altrui non devono finire in mano a terzi.
:::

## Ripristinare un backup {#restore}

1. Scegli **File › Backup** e fai clic su **Ripristina**.
2. Scegli il file. Paxon ne mostra data e contenuto.
3. Se richiesta, inserisci la password del backup e fai clic su **Apri**.
4. Scegli le parti da riprendere e fai clic su **Ripristina**.

Paxon chiude tutte le connessioni e si riavvia. Lo stato precedente rimane, con le sue password, nella cartella `Backups` accanto alle
impostazioni e si può ripristinare allo stesso modo.

Le chiavi con cui altri computer accedono a questo sono una scelta a parte. Riprendile solo se il computer sostituisce quello del backup; due
computer con le stesse chiavi si disturbano a vicenda.

::: tip
Dopo il trasferimento su un altro computer controlla in **Strumenti › Impostazioni › Dispositivi** le porte seriali e le schede audio; di
solito i loro nomi cambiano.
:::

## Pacchetto di diagnosi {#diagnosis}

Il **Pacchetto di diagnosi** nella stessa finestra contiene registri, versioni, nomi e dimensioni dei file di Paxon e le impostazioni senza
password e chiavi, ma con nominativi e indirizzi. Cedilo solo in modo mirato.

## Cartella dei dati {#folders}

| Sistema | Cartella |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Chiudi Paxon prima di modificare a mano i file in essa contenuti. Il contenuto è descritto in [Cartelle e file](page:reference#files).
