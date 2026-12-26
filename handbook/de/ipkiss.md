IPKISS bindet einen TNC4e über Ethernet an. Jeder Funkport des TNC hat eine eigene IP-Adresse und ist in Paxon ein eigenes Gerät. Der
Kanalzugriff liegt im TNC, Layer 2 in Paxon.

Die Implementierung beruht auf Mitschnitten und ist noch mit keinem echten TNC erprobt; Rückmeldungen sind willkommen.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC4e von DL4SAI und DL1GJI | mit dem Programm `ipkiss`, bis zu drei Funkports |

Serielle TNCs an einem Netzwerkadapter sprechen dagegen KISS über TCP und gehören zur Geräteart [Direwolf](page:direwolf#hardware).

## Voraussetzungen {#needs}

- TNC4e im selben Netz,
- IP-Adresse jedes Funkports,
- dieser Rechner als Ziel in der Konfiguration des TNC; er sendet empfangene Frames nur dorthin.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `IPKISS`.
2. Trag unter **Adresse des TNC** die Adresse des Funkports ein.
3. Wähle unter **Übertragung** `AXUDP` oder `AXIP`, entsprechend dem Aufruf von `ipkiss` auf dem TNC.
4. Klicke auf **OK**, leg weitere Funkports ebenso an und klicke dann auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Übertragung** | `AXUDP` mit UDP-Port 93 oder `AXIP` |
| **Prüfsumme der Frames auswerten** | auszuschalten, wenn der TNC mit `ipkiss -c` läuft |
| **TXDELAY**, **Persistenz**, **Slottime**, **TXTAIL** | werden je Funkport einmal je Minute an den TNC übertragen |

## Berechtigung {#rights}

`AXIP` erfordert auf jedem System die Berechtigung für Raw Sockets, siehe [AXIP](page:axip#rights). `AXUDP` erfordert eine nur unter
Linux, weil Port 93 unter 1024 liegt:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

Die Capability gilt für alle Benutzer des Rechners und ist nach jeder Aktualisierung neu zu setzen. Starte Paxon danach neu.

## Fehlersuche {#trouble}

**Bereit**, aber kein Empfang
:   Der Status bezieht sich auf den Socket; einen stummen TNC erkennt Paxon nicht. Sobald der TNC sich meldet, nennt der Status seine
    Version. Prüfe dort, ob dieser Rechner als Ziel eingetragen ist.

»Datagramme mit falscher Prüfsumme (FCS) verworfen«
:   Der TNC läuft mit `ipkiss -c`. Schalte **Prüfsumme der Frames auswerten** aus.
