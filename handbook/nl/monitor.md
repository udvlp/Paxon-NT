De monitor toont alle verzonden en ontvangen AX.25-frames van de radiokanalen. Hij loopt onder in het venster mee; `F12` of **Monitor**
in de kanaalbalk toont hem op volledige grootte.

![De monitor, daaronder de gehoorde stations](scene:monitor)

## Opbouw van een regel {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Deel | Betekenis |
|---|---|
| `000` | radiokanaal: `0` is het nummer van het [apparaat](page:devices#order), `00` de poort daarop |
| `DL2ABC-7 > DB0ABC` | bron en doel |
| `v DB0XYZ*` | digipeaterpad; `*` markeert digipeaters die het frame al hebben herhaald (H-bit) |
| `I21` | frametype met N(R) en N(S), hier N(R) = 2 en N(S) = 1; bij `RR`, `RNR`, `REJ` en `SREJ` alleen N(R) |
| `^` | command/response en poll/final, zie hieronder |

| Teken | C/R | P/F |
|---|---|---|
| `^` | command | 0 |
| `+` | command | 1 (poll) |
| `v` | response | 0 |
| `-` | response | 1 (final) |

De inhoud staat groen onder de kop. Ontvangen frames zijn blauw, verzonden rood.

## Frametypen {#types}

| Type | Functie |
|---|---|
| `SABM`, `SABME` | verbindingsopbouw met modulo 8 (AX.25 2.0) of modulo 128 (AX.25 2.2) |
| `UA` | bevestiging van `SABM`, `SABME` en `DISC` |
| `DM` | verbinding geweigerd, of er bestaat geen verbinding |
| `DISC` | verbinding verbreken |
| `I` | informatieframe, genummerd en te bevestigen |
| `RR` | klaar voor ontvangst, bevestigt alle frames tot en met N(R) - 1 |
| `RNR` | als `RR`, maar niet klaar voor ontvangst |
| `REJ` | vraagt alle frames vanaf N(R) opnieuw op |
| `SREJ` | vraagt alleen het frame N(R) opnieuw op (AX.25 2.2) |
| `FRMR` | protocolfout |
| `XID`, `TEST` | onderhandeling over parameters, test van het traject |
| `UI` | datagram zonder verbinding en bevestiging: bakens, APRS |

Veel `REJ` en herhaald verzonden I-frames met dezelfde N(S) wijzen op overdrachtsfouten of collisions. Blijft een `SABM` onbeantwoord, dan
ontvangt het tegenstation jou niet, of ontvang jij het antwoord niet.

Frames met een andere laag 3 dan tekst zijn aan het eind gemarkeerd, bijvoorbeeld met `NET/ROM`, `FLEXNET` of `IP`. Wat NET/ROM- en
FlexNet-nodes elkaar melden, geeft Paxon leesbaar weer, [APRS-frames](page:beacon-aprs#others) gedecodeerd.

## Filters {#filter}

Onder **Extra › Instellingen › Monitor** kun je frametypen en inhoud verbergen, bijvoorbeeld met **Status** alle frames zonder
gebruikersgegevens. Het voorbeeld ernaast toont het effect.

**Alleen roepnamen**
:   Frames van of naar deze roepnamen, gescheiden door spaties. `DG1*` staat voor alle roepnamen die zo beginnen; zonder SSID zijn alle
    SSID’s bedoeld.

**Kanaal**
:   Frames van één radiokanaal. **Alle kanalen** heft de beperking op.

Een actief filter staat in de statusbalk van de monitor.

## Opname {#record}

**Bestand › Monitor opnemen** schrijft alle frames ongefilterd en met tijdstempel in een bestand (pcapng) voor
[Wireshark](https://www.wireshark.org/). Hetzelfde commando beëindigt de opname.

De weergegeven tekst sla je op met **Bestand › Opslaan** terwijl de monitor is gekozen.

::: warning
Opnamen bevatten ook het verkeer van andere stations. Geef ze alleen gericht door, bijvoorbeeld aan een sysop om een probleem te
zoeken.
:::
