Een reservekopie bundelt instellingen, stationsdatabase, geluiden en PGP-sleutels van de stations in één bestand. Je kunt hem op elk
ondersteund besturingssysteem terugzetten.

## Reservekopie maken {#make}

![Het dialoogvenster «Reservekopie»](scene:backup)

1. Kies **Bestand › Reservekopie**.
2. Bepaal wat er verder in komt:
    - **Teksten van de kanalen meenemen**: inhoud van de uitvoervensters.
    - **Wachtwoorden en sleutels meenemen, versleuteld**: vereist een wachtwoord voor de reservekopie. Zonder dit wachtwoord zijn
      alleen de toegangsgegevens verloren, de overige inhoud blijft leesbaar.
3. Klik op **Kopie maken** en kies waar het bestand komt.

Zonder de tweede optie bevat de reservekopie geen wachtwoorden.

::: since 4.0.4069
Met de ingebouwde mailbox verschijnt ook **Berichten van de mailbox meenemen**. Berichten van anderen horen niet in handen van derden.
:::

## Reservekopie terugzetten {#restore}

1. Kies **Bestand › Reservekopie** en klik op **Terugzetten**.
2. Kies het bestand. Paxon toont datum en inhoud.
3. Vul zo nodig het wachtwoord van de reservekopie in en klik op **Openen**.
4. Kies de onderdelen die je wilt overnemen en klik op **Terugzetten**.

Paxon verbreekt alle verbindingen en start opnieuw. De vorige toestand blijft met de wachtwoorden bewaard in de map `Backups` naast de
instellingen en is op dezelfde manier te herstellen.

De sleutels waarmee andere computers bij deze computer kunnen, zijn een aparte keuze. Neem ze alleen over als de computer de gekopieerde
vervangt; twee computers met dezelfde sleutels storen elkaar.

::: tip
Controleer na de verhuizing naar een andere computer onder **Extra › Instellingen › Apparaten** de seriële poorten en geluidskaarten;
hun namen veranderen meestal.
:::

## Diagnosepakket {#diagnosis}

Het **Diagnosepakket** in hetzelfde dialoogvenster bevat logbestanden, versies, namen en grootten van de bestanden van Paxon en de
instellingen zonder wachtwoorden en sleutels, maar met roepnamen en adressen. Geef het alleen gericht door.

## Gegevensmap {#folders}

| Systeem | Map |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Sluit Paxon af voordat je bestanden daarin met de hand wijzigt. De inhoud wordt beschreven onder
[Mappen en bestanden](page:reference#files).
