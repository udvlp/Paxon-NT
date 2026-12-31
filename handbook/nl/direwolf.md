Dit soort apparaat verbindt Paxon met KISS via TCP met Dire Wolf of een ander softwaremodem, lokaal of op een andere computer. Laag 2
draait in Paxon.

::: since 4.0.4070
Dit soort apparaat heet `KISS via TCP`; tot en met versie 4.0.4069 was dat `Direwolf`.
:::

Alleen om een geluidskaart te gebruiken heb je Dire Wolf niet nodig; daarvoor heeft Paxon een eigen [soundmodem](page:soundmodem).

## Geschikte programma’s {#hardware}

| Programma | TCP-poort |
|---|---|
| Dire Wolf | 8001 |
| SoundModem van UZ7HO | 8100, in de instellingen daarvan in te schakelen |
| QtSoundModem | volgens de instellingen daarvan |
| `ser2net` met een KISS-TNC | volgens de configuratie daarvan |

Dit soort apparaat is ontwikkeld voor Dire Wolf. Met de genoemde programma’s zelf is het nog niet beproefd.

## Vereisten {#needs}

- een geconfigureerd softwaremodem,
- adres en TCP-poort van de KISS-server daarvan.

## Instellen {#setup}

![De eigenschappen van een apparaat voor KISS via TCP](scene:direwolf)

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `KISS via TCP`.
2. Vul onder **Computer** adres of naam in; `localhost` staat voor je eigen computer.
3. **KISS-poort** kiest het radiokanaal van het programma, beginnend met 0.
4. Klik op **OK** en dan op **Toepassen**.

De status noemt vanaf Dire Wolf 1.7 de versie daarvan. Is de server niet bereikbaar, dan probeert Paxon elke vijf seconden opnieuw
verbinding te maken.

## Dire Wolf automatisch starten {#start}

1. Zet **Direwolf starten als hij niet op deze computer draait** aan.
2. Vul onder **Programma** het volledige pad in als `direwolf` niet in het zoekpad staat.
3. Geef onder **Configuratiebestand** de `direwolf.conf` op.

Onder Windows draait Dire Wolf in een eigen consolevenster. Het draait door nadat Paxon is afgesloten. Na een crash start Paxon het
opnieuw, hooguit één keer per minuut.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **TNC-parameters sturen** | stuurt TXDELAY, persistentie en slottime; zonder vinkje gelden de waarden uit `direwolf.conf` |
| **TXDELAY** | tijd na het opkomen van de zender in eenheden van 10 ms; 30 is 300 ms |

## Problemen oplossen {#trouble}

Het apparaat wordt niet gereed
:   Controleer of het programma draait en de poort klopt; bij Dire Wolf staat die in `direwolf.conf` onder `KISSPORT`. Op een andere
    computer moet de firewall de poort toelaten.

Dire Wolf start niet
:   Controleer het pad van het programma en start Dire Wolf met hetzelfde configuratiebestand in een terminal om de foutmelding te zien.

De zender komt niet op
:   De PTT wordt door Dire Wolf gestuurd; controleer de regel `PTT` in `direwolf.conf`.
