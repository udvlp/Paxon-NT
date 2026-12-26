Mit IPKISS hängt ein TNC am Netzwerk statt an einer seriellen Schnittstelle. Jeder seiner Funkkanäle hat eine eigene
IP-Adresse und ist in Paxon ein eigenes Gerät.

IPKISS ist nach Mitschnitten gebaut und noch mit keinem echten TNC erprobt. Schreib uns, ob es bei dir geht.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC4e von DL4SAI und DL1GJI | mit dem Programm `ipkiss`; bis zu drei Funkkanäle, Anschluss über Ethernet |

Ein gewöhnlicher TNC an einem Netzwerkadapter ist etwas anderes: Er spricht KISS über TCP. Nimm für ihn das Gerät
[Direwolf](page:direwolf#hardware).

## Was du brauchst {#needs}

- den TNC4e im selben Netz wie dein Rechner,
- die IP-Adresse jedes Funkkanals,
- im TNC diesen Rechner als Ziel. Er schickt alles Gehörte nur dorthin.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `IPKISS`.
2. Trag unter **Adresse des TNC** die Adresse des Funkkanals ein.
3. Wähl unter **Übertragung** `AXUDP` oder `AXIP`, so wie IPKISS auf dem TNC gestartet ist.
4. Klicke auf **OK**, leg den nächsten Funkkanal genauso an und klicke dann auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Übertragung** | `AXUDP` mit dem Port 93, oder `AXIP` ohne Ports |
| **Prüfsumme der Frames auswerten** | aus, wenn der TNC mit `ipkiss -c` läuft |
| **TXDELAY**, **Persistenz**, **Slottime**, **TXTAIL** | bekommt der TNC jede Minute neu, für jeden Funkkanal eigene |

## Das Recht dazu {#rights}

Mit `AXIP` braucht Paxon auf jedem System ein besonderes Recht, siehe [AXIP](page:axip#rights). Mit `AXUDP` braucht es nur unter
Linux eins, weil der Port 93 unter 1024 liegt:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

Der Befehl gilt für alle Benutzer des Rechners, und du musst ihn nach jeder neuen Version wiederholen. Beende Paxon danach und
starte es neu.

## Es klappt nicht? {#trouble}

»Bereit«, aber nichts kommt an
:   Das heißt hier nur, dass dieser Rechner bereit ist. Ein stummer TNC fällt Paxon nicht auf. Meldet er sich, nennt der
    Status seine Version. Prüf im TNC, ob dieser Rechner als Ziel eingetragen ist.

»Datagramme mit falscher Prüfsumme (FCS) verworfen«
:   Der TNC läuft mit `ipkiss -c`. Nimm den Haken bei **Prüfsumme der Frames auswerten** weg.
