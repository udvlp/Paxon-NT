Via het TCP-protocol van de AGW Packet Engine gebruikt Paxon de radiokanalen van andere programma’s. Er worden volledige AX.25-frames
overgedragen; laag 2 draait in Paxon.

## Geschikte programma’s {#hardware}

| Programma | TCP-poort |
|---|---|
| AGW Packet Engine en Packet Engine Pro | 8000 |
| SoundModem van UZ7HO | 8000, in de instellingen daarvan in te schakelen |
| Dire Wolf | 8000; beter is het soort apparaat [KISS via TCP](page:direwolf) |

Biedt een programma ook KISS via TCP, kies dan [KISS](page:direwolf#hardware).

Dit soort apparaat is nog niet met een echte AGWPE-server beproefd; ervaringen zijn welkom.

## Vereisten {#needs}

- een geconfigureerd programma met AGWPE-server,
- het adres en de TCP-poort daarvan.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `AGWPE`.
2. Vul **Computer** en **TCP-poort** in; `localhost` staat voor je eigen computer.
3. Kies onder **Radiopoort van de server** het radiokanaal, beginnend met 1.
4. Klik op **OK** en dan op **Toepassen**.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Radiopoort van de server** | radiokanaal in het andere programma; per kanaal één apparaat |
| **Gebruiker**, **Wachtwoord** | alleen als de server een aanmelding verlangt |

TXDELAY en kanaaltoegang stel je in het andere programma in.

::: warning
Gebruiker en wachtwoord worden onversleuteld verzonden. Gebruik ze alleen in vertrouwde netwerken en niet voor andere toegang.
:::

## Problemen oplossen {#trouble}

«De server antwoordt niet (gebruiker en wachtwoord controleren)»
:   De aanmelding ontbreekt of is afgewezen.

«De server heeft geen radiopoort …»
:   De **Radiopoort van de server** is hoger dan het aantal kanalen ervan.

«Dit is geen AGWPE-server (TCP-poort controleren)»
:   Op de poort antwoordt een ander programma, vaak de KISS-server op 8001.

Het apparaat wordt niet gereed
:   Paxon probeert het elke 5 seconden opnieuw, de status noemt de reden. Controleer of het programma draait en de AGWPE-server daarvan is
    ingeschakeld. Op een andere computer moet de firewall de poort toelaten.
