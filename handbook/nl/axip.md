AXIP brengt AX.25-frames rechtstreeks in IP-pakketten over (protocol 93, RFC 1226), zonder UDP en zonder poorten. Routers met NAT geven
het protocol meestal niet door; [AXUDP](page:axudp) is daarom de betere keuze als het tegenstation het ondersteunt.

## Geschikte tegenstations {#hardware}

| Software van het tegenstation | Opmerking |
|---|---|
| (X)NET | ondersteunt ook AXUDP |
| LinBPQ en BPQ32 | ondersteunen ook AXUDP |
| JNOS | |
| `ax25ipd` onder Linux | ondersteunt ook AXUDP |

De gegevens berusten op de beschrijvingen van de programma’s; niet elk programma is met Paxon NT beproefd.

## Vereisten {#needs}

- IPv4-adressen van beide kanten,
- een traject zonder NAT, bijvoorbeeld in het eigen netwerk of in HAMNET,
- het [recht](page:axip#rights) voor raw sockets.

## Instellen {#setup}

1. Kies **Extra › Instellingen › Apparaten**, klik op **Toevoegen** en kies `AXIP`.
2. Vul **Tegenstation** en **Naam** in. Per tegenstation is maar één apparaat mogelijk, omdat het alleen aan het adres wordt herkend.
3. Klik op **OK** en dan op **Toepassen**.

## Recht {#rights}

| Systeem | Vereist |
|---|---|
| Linux | `CAP_NET_RAW` voor `paxon-core` |
| macOS | root; onder Paxon niet beschikbaar, gebruik AXUDP |
| Windows | start met «Als administrator uitvoeren» en een firewallregel |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

De capability geldt voor alle gebruikers van de computer en moet na elke update opnieuw worden gezet. Start Paxon daarna opnieuw.

Draait Paxon [vanaf de start van de computer](page:without-window#system-service), dan werkt `setcap` niet. Open in plaats daarvan
`sudo systemctl edit paxon-core.service`, vul deze regels in en herstart met `sudo systemctl restart paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Onder Windows is AXIP in deze modus niet mogelijk, omdat het account `LocalService` geen beheerdersrechten heeft.

Windows, in een opdrachtprompt met beheerdersrechten en het adres van het tegenstation:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Problemen oplossen {#trouble}

«AXIP heeft … nodig»
:   Het [recht](page:axip#rights) ontbreekt. Andere apparaten hebben daar geen last van.

«Een ander AXIP-apparaat heeft het tegenstation … al»
:   Twee apparaten hebben hetzelfde tegenstation.

**Gereed**, maar geen ontvangst
:   Een router of firewall op het traject verwerpt protocol 93. Wijk zo mogelijk uit naar AXUDP.
