Questa pagina descrive l’uso a distanza nella rete locale. Dispositivi e connessioni girano sul *computer radio*, li si comanda da un secondo
computer, qui il *portatile*. Su entrambi è installato Paxon, possibilmente nella stessa versione.

## Configurare il computer radio {#radio-computer}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Raggiungibile da altri computer**.
2. Scegli nella pagina **Accesso** l’impostazione **Nella rete locale** e fai clic su **Applica**.
3. Annota l’indirizzo mostrato sotto, nell’immagine `192.0.2.34`. Un altro indirizzo o una porta diversa dalla 7040 si impostano in
   **Altro**.

![La finestra di dialogo «Raggiungibile da altri computer» con un portatile autorizzato](scene:remote-access)

Ogni computer che accede ha bisogno di una propria chiave:

4. Fai clic su **Autorizza un computer**.
5. Assegna un nome, per esempio `laptop`, e fai clic su **Autorizza**.
6. Trasferisci la *riga di accesso* mostrata sul portatile con **Copia**.

![La riga di accesso per il portatile come codice QR e come testo](scene:allow-computer)

::: warning
La riga di accesso contiene la chiave. Chi la possiede e raggiunge la rete può trasmettere con il tuo nominativo. Trasferiscila per una via
sicura ed eliminane poi le copie.
:::

## Configurare il portatile {#laptop}

1. Fai clic sul nome del computer a destra nella barra dei menu e scegli **Aggiungi un altro computer**.
2. Incolla la riga in **Riga di accesso**; dagli appunti Paxon la prende da sé. Dopo la lettura il campo viene svuotato.
3. Fai clic su **A mano** e inserisci in **Indirizzo** l’indirizzo del computer radio: `192.0.2.34`. Senza relay non è contenuto nella riga
   di accesso.
4. **Nome breve** stabilisce il nome nella barra dei menu, per esempio `funkpc`; se vuoto, vale il nome dell’altro computer.
5. Fai clic su **OK**.

![La finestra di dialogo «Aggiungi un altro computer» con l’indirizzo del computer radio](scene:add-computer)

Paxon prova la connessione. Se non riesce, la finestra ne indica il motivo e, se lo desideri, aggiunge comunque il computer.

Paxon passa al computer radio. Nella barra dei menu compare `funkpc` con un globo, le console mostrano il testo di quel computer. Al prossimo
avvio il portatile ristabilisce da sé la connessione.

## Passare da un computer all’altro {#switch}

Un clic sul nome del computer apre l’elenco; la prima voce è il proprio computer. Le connessioni radio esistenti restano anche quando cambi
computer.

Paxon deve essere in funzione sul computer radio; per l’uso senza una finestra aperta vedi
[Funzionamento senza finestra](page:without-window). File, più finestre e interruzioni della connessione sono trattati in
[Lavorare sull’altro computer](page:working-remotely).

## Bloccare un accesso {#block}

Scegli sul computer radio la voce in **Computer autorizzati** e fai clic su **Blocca**. La connessione viene chiusa subito e la chiave non è
più valida. Se un computer va perso, fallo immediatamente.

## Risoluzione dei problemi {#trouble}

«L’altro computer non è raggiungibile»
:   Controlla che Paxon sia in funzione sul computer radio e che l’indirizzo sia giusto. Il suo firewall deve ammettere la porta TCP 7040
    dalla rete locale, su Linux con ufw tramite `sudo ufw allow 7040/tcp`, su Windows consentendo l’accesso nelle reti private.

«L’altro computer non conosce questa chiave»
:   L’accesso è stato bloccato o rilasciato di nuovo con lo stesso nome. Autorizza di nuovo il computer e usa la nuova riga di accesso.

Dopo qualche tempo la connessione non riesce più
:   Il computer radio ha ricevuto un altro indirizzo via DHCP. Configura nel router un’assegnazione fissa.

**OK** è grigio
:   Il testo sopra indica il dato mancante.
