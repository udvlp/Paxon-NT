Paxon kan bij GitHub naar nieuwe versies zoeken en ze installeren. Instellingen en gegevens blijven daarbij behouden.

## Automatisch zoeken {#automatic}

Na toestemming bij de eerste start vraagt Paxon bij elke start en daarna elk uur. De instelling heet **Regelmatig controleren of er een
nieuwe versie van Paxon is** en staat onder **Extra › Instellingen › Geavanceerd**.

De aanvraag gaat naar `api.github.com`. GitHub komt daarbij IP-adres, tijdstip en programmaversie (`User-Agent: Paxon-NT/…`) te weten,
verder niets.

Een nieuwe versie verschijnt als gemarkeerde knop met haar nummer in de menubalk, links van de computer. Een klik erop downloadt en
installeert die en start Paxon opnieuw. Bestaande verbindingen zet het daarna voort. Bij ZIP en `tar.gz` opent de klik de downloadpagina.

## Zelf zoeken {#now}

Zelf zoeken vraagt GitHub ook als het automatische zoeken is uitgeschakeld.

1. Kies **Info › Zoeken naar updates**.
2. Bevestig de installatie van een gevonden versie met **Ja**.
3. Paxon downloadt en installeert die en start opnieuw. Bestaande verbindingen zet het daarna voort zoals na het
   [afsluiten](page:connecting#quit).

| Pakket | Installatie |
|---|---|
| Windows-installatieprogramma | door Paxon; Windows vraagt om beheerdersrechten |
| macOS, AppImage | door Paxon |
| Linux-pakketten | door Paxon, na invoer van het beheerderswachtwoord |
| ZIP, `tar.gz` | met de hand; Paxon opent de downloadpagina |

## Controle van de download {#check}

Pakket en `SHA256SUMS.txt` komen uit dezelfde release op GitHub. Er wordt alleen geïnstalleerd als de checksum klopt, onder Windows
bovendien alleen met een geldige handtekening van dezelfde uitgever als bij het geïnstalleerde programma.

*Linux-pakketten*
:   Het systeem vraagt via `pkexec` om het wachtwoord. Daarna downloadt `paxon-core` met rootrechten de pakketten `paxon-core` en
    `paxon`, controleert ze en installeert ze met het pakketbeheer. Voor de herstart vraagt Paxon om bevestiging.

*AppImage*
:   Heet het bestand zoals in de release (`Paxon-<versie>-x86_64.AppImage`), dan krijgt ook het nieuwe zijn naam uit de release. Een
    hernoemd bestand houdt zijn naam.

Draait Paxon op de achtergrond of zonder venster, dan wordt ook dat deel vervangen en opnieuw gestart.

## Wijzigingen {#whats-new}

Alle wijzigingen staan in het [wijzigingslogboek](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md) (Engels). De
geïnstalleerde versie toont **Info › Over**.

## Problemen oplossen {#trouble}

«Het zoeken naar een nieuwe versie is mislukt»
:   Geen verbinding met GitHub, bijvoorbeeld door ontbrekende internettoegang of een firewall. Paxon herhaalt het zoeken.

«Paxon NT … kan hier niet worden geïnstalleerd, omdat …»
:   Onder Linux ontbreekt `pkexec` of in de sessie een polkit-agent die om het wachtwoord vraagt. Installeer de pakketten met de hand.

«Paxon NT … kon niet worden gedownload»
:   Download het pakket met de hand en [installeer](page:install) het over de aanwezige versie.
