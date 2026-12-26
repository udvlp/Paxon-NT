AXIP überträgt AX.25-Frames direkt in IP-Paketen (Protokoll 93, RFC 1226), ohne UDP und ohne Ports. Router mit NAT leiten das
Protokoll meist nicht weiter; [AXUDP](page:axudp) ist daher vorzuziehen, wenn die Gegenstation es unterstützt.

## Geeignete Gegenstationen {#hardware}

| Software der Gegenstation | Hinweis |
|---|---|
| (X)NET | unterstützt auch AXUDP |
| LinBPQ und BPQ32 | unterstützen auch AXUDP |
| JNOS | |
| `ax25ipd` unter Linux | unterstützt auch AXUDP |

Die Angaben beruhen auf den Beschreibungen der Programme; nicht jedes ist mit Paxon NT erprobt.

## Voraussetzungen {#needs}

- IPv4-Adressen beider Seiten,
- eine Strecke ohne NAT, etwa im eigenen Netz oder im HAMNET,
- die [Berechtigung](page:axip#rights) für Raw Sockets.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AXIP`.
2. Trag **Gegenstation** und **Bezeichnung** ein. Je Gegenstation ist nur ein Gerät möglich, da sie allein an der Adresse erkannt
   wird.
3. Klicke auf **OK** und dann auf **Übernehmen**.

## Berechtigung {#rights}

| System | Erforderlich |
|---|---|
| Linux | `CAP_NET_RAW` für `paxon-core` |
| macOS | root; unter Paxon nicht verfügbar, verwende AXUDP |
| Windows | Start mit »Als Administrator ausführen« und eine Firewallregel |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

Die Capability gilt für alle Benutzer des Rechners und ist nach jeder Aktualisierung neu zu setzen. Starte Paxon danach neu.

Läuft Paxon [ab dem Start des Rechners](page:without-window#system-service), wirkt `setcap` nicht. Öffne stattdessen
`sudo systemctl edit paxon-core.service`, trag diese Zeilen ein und starte mit `sudo systemctl restart paxon-core.service` neu:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Unter Windows ist AXIP in dieser Betriebsart nicht möglich, weil das Konto `LocalService` keine Administratorrechte hat.

Windows, in einer Eingabeaufforderung mit Administratorrechten und der Adresse der Gegenstation:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Fehlersuche {#trouble}

»AXIP braucht …«
:   Die [Berechtigung](page:axip#rights) fehlt. Andere Geräte sind davon nicht betroffen.

»Ein anderes AXIP-Gerät hat schon die Gegenstation …«
:   Zwei Geräte haben dieselbe Gegenstation.

**Bereit**, aber kein Empfang
:   Ein Router oder eine Firewall auf der Strecke verwirft Protokoll 93. Weich nach Möglichkeit auf AXUDP aus.
