AXIP schickt die Pakete als eigenes Protokoll mit der Nummer 93 durchs Netz, ohne UDP und ohne Ports. Die meisten Router zu
Hause lassen das nicht durch. Nimm es nur, wenn die Gegenstation kein [AXUDP](page:axudp) kann.

## Geeignete Gegenstationen {#hardware}

| Programm der Gegenstation | Hinweis |
|---|---|
| (X)NET | kann auch AXUDP |
| LinBPQ und BPQ32 | können auch AXUDP |
| JNOS | |
| `ax25ipd` unter Linux | kann auch AXUDP |

Das sind Beispiele nach den Beschreibungen der Programme; nicht jedes davon ist mit Paxon NT erprobt.

## Was du brauchst {#needs}

- die Adresse der Gegenstation; sie braucht deine,
- einen Weg ohne Router dazwischen, der Adressen übersetzt, etwa im eigenen Netz oder im HAMNET,
- ein besonderes [Recht](page:axip#rights) auf deinem Rechner.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AXIP`.
2. Trag die **Gegenstation** ein und eine **Bezeichnung**. Jede Gegenstation kann nur ein Gerät haben.
3. Klicke auf **OK** und dann auf **Übernehmen**.

## Das Recht für AXIP {#rights}

AXIP geht am gewöhnlichen Netzwerk des Betriebssystems vorbei. Dafür braucht Paxon ein besonderes Recht:

| System | Was zu tun ist |
|---|---|
| Linux | Gib `paxon-core` das Recht, mit dem Befehl unten. |
| Windows | Starte Paxon mit der rechten Maustaste über »Als Administrator ausführen«. |
| macOS | Es braucht root-Rechte, die Paxon dort nicht hat. Nimm AXUDP. |

Unter Windows muss außerdem die Firewall die Pakete hereinlassen. Gib in einer Eingabeaufforderung als Administrator ein, mit
der Adresse deiner Gegenstation:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

Unter Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

Der Befehl gilt für alle Benutzer des Rechners, und du musst ihn nach jeder neuen Version wiederholen. Beende Paxon danach und
starte es neu.

## Es klappt nicht? {#trouble}

»AXIP braucht …«
:   Das [Recht](page:axip#rights) fehlt. Alle anderen Geräte laufen trotzdem.

»Ein anderes AXIP-Gerät hat schon die Gegenstation …«
:   Ohne Ports kann Paxon zwei Geräte zur selben Adresse nicht unterscheiden. Entferne eins.

Das Gerät ist bereit, aber nichts kommt an
:   Ein Router oder eine Firewall auf dem Weg wirft das Protokoll 93 weg. Frag deine Gegenstation nach AXUDP.
