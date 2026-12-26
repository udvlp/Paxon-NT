Paxon herkent de berichtenlijsten van de gangbare mailboxsystemen. Daarin kun je berichten markeren om ze te lezen of te verwijderen;
Paxon verzendt de bijbehorende commando’s.

## Lijst opvragen {#list}

De commando’s voor lijst en lezen hangen af van de mailboxsoftware:

| Mailbox | Lijst | Lezen |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Berichten markeren {#mark}

Herkende lijstregels hebben een stip aan de rand. Een klik markeert het bericht om te lezen, nog een klik heft de markering op.

![Een lijst in de mailbox: twee berichten gemarkeerd om te lezen, één om te verwijderen](scene:mailbox-list)

Met het toetsenbord:

1. `F11` zet de cursor op de laatste regel van de nieuwste lijst.
2. `R` of de spatiebalk markeert om te lezen, `E` om te verwijderen; dezelfde toets heft de markering op.
3. `Enter` verzendt de commando’s voor alle gemarkeerde berichten.
4. `F11` springt terug naar het einde.

`Ctrl` en `Pijl omhoog` of `Pijl omlaag` gaat naar de vorige of volgende lijst. Het contextmenu bevat dezelfde functies: **Bericht
markeren om te lezen**, **Bericht markeren om te verwijderen** en **Commando’s verzenden**.

Of een bericht mag worden verwijderd, bepaalt de mailbox; meestal kan dat alleen met eigen berichten.

## Berichten opslaan {#save}

1. Start met **Bestand › Opslaan** de opname.
2. Vraag het bericht op.
3. Beëindig de opname met **Opslaan**.

Bestanden in berichten, zoals 7Plus-delen, herkent Paxon zelf, zie [Bestanden ontvangen](page:receive-files) en
[7Plus](page:seven-plus).

## Berichten schrijven {#write}

Het gebruikelijke commando is `s` met geadresseerde of rubriek, daarna vraagt de mailbox om de titel. De tekst kun je in het invoervak
voorbereiden met `Ctrl` en `Enter`, of via het [verzendvenster](page:send-files#text) inclusief commando en eindteken verzenden.

## Aanmelden met wachtwoord {#login}

Paxon beantwoordt de wachtwoordvragen volgens BayCom, MD5 en DieBox, zie [Wachtwoorden](page:passwords).

::: tip
Verschijnen er geen stippen aan de rand, dan kent Paxon het formaat van de lijst niet. Een melding via de link onder aan deze pagina, met
een paar regels van de lijst en de naam van de mailboxsoftware, is genoeg om het toe te voegen.
:::
