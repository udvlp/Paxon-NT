IPKISS sluit een TNC4e aan via ethernet. Elke radiopoort van de TNC heeft een eigen IP-adres en is in Paxon een eigen apparaat. De
kanaaltoegang zit in de TNC, laag 2 in Paxon.

De implementatie berust op opgenomen verkeer en is nog met geen enkele echte TNC beproefd; ervaringen zijn welkom.

## Geschikte apparaten {#hardware}

| Apparaat | Opmerking |
|---|---|
| TNC4e van DL4SAI en DL1GJI | met het programma `ipkiss`, tot drie radiopoorten |

Seriële TNC's aan een netwerkadapter spreken daarentegen KISS via TCP en horen bij het soort apparaat
[Direwolf](page:direwolf#hardware).

## Vereisten {#needs}

- TNC4e in hetzelfde netwerk,
- IP-adres van elke radiopoort,
- deze computer als doel in de configuratie van de TNC; die stuurt ontvangen frames alleen daarheen.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `IPKISS`.
2. Vul onder **Adres van de TNC** het adres van de radiopoort in.
3. Kies onder **Transport** `AXUDP` of `AXIP`, overeenkomstig de aanroep van `ipkiss` op de TNC.
4. Klik op **OK**, voeg verdere radiopoorten net zo toe en klik dan op **Toepassen**.

## Instellingen {#settings}

| Instelling | Betekenis |
|---|---|
| **Transport** | `AXUDP` met UDP-poort 93 of `AXIP` |
| **Checksum van de frames controleren** | uit te schakelen als de TNC met `ipkiss -c` draait |
| **TXDELAY**, **Persistentie**, **Slottime**, **TXTAIL**, **Volledig duplex** | worden per radiopoort eens per minuut en na een reset naar de TNC gestuurd |

## Recht {#rights}

`AXIP` vereist op elk systeem het recht voor raw sockets, zie [AXIP](page:axip#rights). `AXUDP` vereist alleen onder Linux een recht, omdat
poort 93 onder 1024 ligt:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

De capability geldt voor alle gebruikers van de computer en moet na elke update opnieuw worden gezet. Start Paxon daarna opnieuw. Draait
Paxon [vanaf de start van de computer](page:without-window#system-service), dan geldt de weg via `systemctl edit` zoals bij
[AXIP](page:axip#rights), met `CAP_NET_BIND_SERVICE`.

## Problemen oplossen {#trouble}

**Gereed**, maar geen ontvangst
:   De status slaat op de socket; een zwijgende TNC herkent Paxon niet. Zodra de TNC zich meldt, noemt de status de versie ervan en de
    baudrate van het modem. Controleer daar of deze computer als doel is ingevuld.

«Datagrammen verworpen wegens verkeerde checksum (FCS)»
:   De TNC draait met `ipkiss -c`. Schakel **Checksum van de frames controleren** uit.
