Paxon NT is de opvolger van Paxon 3 en kan ernaast worden geïnstalleerd. Bij de eerste start onder Windows neemt het de instellingen en
de stationsdatabase daarvan over.

## Overgenomen gegevens {#taken}

- eigen roepnamen, kanalen, weergave, kleuren en monitorfilters,
- apparaten met hun parameters,
- mappen, teksten, afstandsbediening en geluiden,
- stationsdatabase met namen, wachtwoorden en notities,
- vensterposities en laatst geroepen stations.

Dit gebeurt eenmalig; Paxon 3 blijft daarbij ongewijzigd. Latere wijzigingen daar worden niet meer overgenomen. De twee programma's
kunnen niet tegelijk dezelfde seriële poort gebruiken.

## Verhuizen naar een andere computer {#other-system}

1. Installeer Paxon NT op de oude computer en start het één keer, zodat het de gegevens van Paxon 3 overneemt.
2. Maak met **Bestand › Reservekopie** een reservekopie, inclusief de wachtwoorden.
3. Zet die terug op de nieuwe computer, zie [Reservekopie en verhuizen](page:backup).

Controleer daarna de poorten onder **Extra › Instellingen › Apparaten**: `COM3` wordt onder Linux bijvoorbeeld `/dev/ttyUSB0`.

Draait Paxon NT niet op de oude computer, exporteer dan met `regedit` de sleutel `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` als
`paxon3.reg` en importeer die op de nieuwe computer met `paxon --import-reg paxon3.reg`, onder Windows met het volledige pad
`"C:\Program Files\Paxon\paxon.exe"`. De stationsdatabase zit niet in deze export.

## Verschillen {#different}

| Paxon 3 | Paxon NT |
|---|---|
| alleen Windows | Linux, macOS en Windows |
| geluidskaart alleen via een extra programma | ingebouwde [soundmodem](page:soundmodem) met FX.25 en IL2P |
| instellingen in het register | TOML-bestanden, zie [Mappen en bestanden](page:reference#files) |
| bitmapletter in vaste grootten | schaalbare letter van 75 tot 300 %, bitmapletter nog steeds te kiezen |
| Windows-1252 | daarnaast UTF-8, per verbinding instelbaar |

Nieuw zijn verder de [lijst van gehoorde stations](page:heard-follow), het volgen van verbindingen van anderen,
[baken en APRS](page:beacon-aprs), de [linkinspector](page:ax25#inspector), het verkleinen van afbeeldingen bij het
[verzenden](page:send-files) en YAPP.

::: tip
De bitmapletter van Paxon 3 krijg je door onder **Extra › Instellingen › Weergave** het vinkje bij **Moderne letter** weg te halen.
:::
