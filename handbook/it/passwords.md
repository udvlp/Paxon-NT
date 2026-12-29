BBS e digipeater autenticano utenti e sysop con metodi challenge-response, in modo che la password non passi mai in chiaro via radio. Paxon
calcola la risposta dalla password salvata.

## Svolgimento {#how}

Dopo un comando come `priv` o `sys` la stazione remota invia una challenge, qui secondo BayCom:

```
DB0ABC> 3 7 1 12 5
```

Sono richiesti i caratteri alle posizioni 3, 7, 1, 12 e 5 della password. Paxon li invia subito, inseriti in una riga di caratteri casuali.

## Inserire una password {#add}

1. Scegli in **Strumenti › Stazioni** la stazione remota.
2. Fai clic su **Aggiungi** nella pagina **Password**.
3. Scegli il nominativo proprio. L’SSID non viene considerato.
4. Scegli **Tipo** e **Metodo**.
5. Inserisci la password; maiuscole, minuscole e spazi sono significativi.

![Una password per DB0XYZ](scene:station-password)

**Tipo**
:   **Utente** per l’accesso come utente, **Sysop** per quello come gestore. Se è inserito un solo tipo, la password vale per entrambi.

**Metodo**
:   Stabilito dalla stazione remota:

| Metodo | Challenge |
|---|---|
| `BayCom` | cinque posizioni nella password |
| `MD5` | stringa tra parentesi quadre: `[1234567890]`; la risposta è l’hash MD5 di stringa e password |
| `DieBox` | data e ora dell’ultimo accesso; la password è una tabella di 1620 caratteri |

::: since 4.0.4067
Il metodo `Winlink` è l’accesso in modalità terminale a un gateway RMS. Dopo `login` il gateway invia tre posizioni nella password, ognuna
come una cifra:

```
Login [718]:
```

Paxon risponde con i caratteri alle posizioni 7, 1 e 8 e tre caratteri casuali, tutti in ordine casuale. Inserisci la password dell’account
Winlink per ogni gateway che usi; il **Tipo** non ha importanza.

La riga `;PQ:` nel saluto del gateway è destinata ai programmi di posta come Winlink Express. Paxon non vi risponde.
:::

## Finestra temporale della risposta {#when}

Paxon risponde solo nelle prime 20 righe dopo la connessione e nelle tre righe dopo un comando proprio: `sys`, `sysop`, `priv`, `pw`,
`password`, `passwd`, `login` o `//sys`. Una stazione remota non può quindi richiedere risposte in qualsiasi momento.

## Risoluzione dei problemi {#trouble}

Paxon non risponde
:   La password deve essere inserita nella voce del nominativo della stazione remota indicato nella barra di stato e per il nominativo
    proprio in uso.

La stazione remota rifiuta
:   Controlla il metodo e l’esatta grafia della password.

::: warning
Le password sono salvate in chiaro nel database delle stazioni. Non cedere questo file ad altri. In un [backup](page:backup) entrano solo su
richiesta e cifrate.
:::
