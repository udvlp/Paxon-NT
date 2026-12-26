Il nominativo mittente di un frame AX.25 non è autenticato. Una firma PGP dimostra autore e integrità di un testo; il testo stesso resta in
chiaro. Paxon non offre la cifratura, perché nel traffico radioamatoriale non è ammessa.

## Configurare GnuPG {#prepare}

Paxon richiede GnuPG 2:

- Linux: pacchetto `gnupg`, di solito già installato.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). Paxon cerca `gpg` in `Program Files\GnuPG\bin`, poi come sugli altri sistemi nel percorso di
  ricerca.

Una coppia di chiavi si crea in Kleopatra (Gpg4win) o con `gpg --quick-gen-key DL1ABC`. La chiave pubblica serve alle stazioni che devono
verificare le tue firme.

## Firmare i testi {#sign}

1. Scegli in **File › Invia** il protocollo **Testo**.
2. Vai all’ultimo passo con **Avanti**.
3. Attiva **Firma** e scegli la chiave in **Chiave privata**.
4. Fai clic su **Fine**. La passphrase la chiede GnuPG stesso.

## Verificare le firme {#check}

Paxon verifica i testi firmati alla ricezione e scrive il risultato nella console:

«La firma è valida.»
:   Testo invariato, la firma corrisponde alla chiave.

«La firma non è valida, il messaggio è stato modificato.»
:   Il testo è stato manipolato o alterato lungo il percorso, per esempio dalla conversione del set di caratteri in una BBS.

«Sconosciuto» con un ID
:   Manca la chiave pubblica del mittente.

**Mostra risultati semplificati delle verifiche delle firme** in **Strumenti › Impostazioni › Avanzate** abbrevia l’output.

## Chiavi pubbliche {#keys}

**Aggiungi automaticamente le chiavi pubbliche al portachiavi** nella stessa pagina inserisce le chiavi pubbliche ricevute in un portachiavi
proprio; di norma è disattivato. Paxon non accetta chiavi segrete.

::: warning
Una chiave ricevuta via radio non è ancora una prova di identità. Confronta l’impronta digitale della chiave con il titolare per un’altra
via.
:::
