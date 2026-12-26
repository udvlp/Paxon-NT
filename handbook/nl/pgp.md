De afzenderroepnaam van een AX.25-frame is niet geauthenticeerd. Een PGP-handtekening bewijst van wie een tekst is en dat hij niet is
gewijzigd; de tekst zelf blijft leesbaar. Versleuteling biedt Paxon niet, omdat die in de amateurdienst niet is toegestaan.

## GnuPG installeren {#prepare}

Paxon heeft GnuPG 2 nodig:

- Linux: pakket `gnupg`, meestal al geïnstalleerd.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). Paxon zoekt `gpg` in `Program Files\GnuPG\bin`, daarna net als op de andere systemen in
  het zoekpad.

Een sleutelpaar maak je in Kleopatra (Gpg4win) of met `gpg --quick-gen-key DL1ABC`. De openbare sleutel hebben de stations nodig die jouw
handtekeningen moeten controleren.

## Teksten ondertekenen {#sign}

1. Kies onder **Bestand › Verzenden** het protocol **Tekst**.
2. Ga met **Volgende** naar de laatste stap.
3. Zet **Ondertekenen** aan en kies onder **Privésleutel** de sleutel.
4. Klik op **Voltooien**. De wachtzin vraagt GnuPG zelf.

## Handtekeningen controleren {#check}

Ondertekende teksten controleert Paxon bij ontvangst en het schrijft het resultaat in het uitvoervenster:

«De handtekening is geldig.»
:   De tekst is ongewijzigd, de handtekening past bij de sleutel.

«De handtekening is ongeldig, het bericht is gewijzigd.»
:   De tekst is gemanipuleerd of onderweg veranderd, bijvoorbeeld door een conversie van de tekenset in een mailbox.

«Onbekend» met een ID
:   De openbare sleutel van de afzender ontbreekt.

**Vereenvoudigde resultaten van de controle van handtekeningen tonen** onder **Extra › Instellingen › Geavanceerd** verkort de uitvoer.

## Openbare sleutels {#keys}

**Openbare sleutels automatisch aan de sleutelbos toevoegen** op dezelfde pagina neemt ontvangen openbare sleutels op in een eigen
sleutelbos; standaard staat dat uit. Geheime sleutels neemt Paxon niet aan.

::: warning
Een via de radio ontvangen sleutel is nog geen bewijs van identiteit. Vergelijk de vingerafdruk langs een andere weg met die van de
eigenaar.
:::
