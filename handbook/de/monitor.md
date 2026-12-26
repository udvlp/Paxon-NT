Der Monitor zeigt alle gesendeten und empfangenen AX.25-Frames der Funkkanäle. Er läuft unten im Fenster mit; `F12` oder
**Monitor** in der Kanalleiste zeigt ihn in voller Größe.

![Der Monitor, darunter die gehörten Stationen](scene:monitor)

## Aufbau einer Zeile {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Teil | Bedeutung |
|---|---|
| `000` | Funkkanal: `0` ist die Nummer des [Geräts](page:devices#order), `00` der Port daran |
| `DL2ABC-7 > DB0ABC` | Quelle und Ziel |
| `v DB0XYZ*` | Digipeaterpfad; `*` markiert Digipeater, die den Frame bereits wiederholt haben (H-Bit) |
| `I21` | Frametyp mit N(R) und N(S), hier N(R) = 2 und N(S) = 1; bei `RR`, `RNR`, `REJ` und `SREJ` nur N(R) |
| `^` | Command/Response und Poll/Final, siehe unten |

| Zeichen | C/R | P/F |
|---|---|---|
| `^` | Command | 0 |
| `+` | Command | 1 (Poll) |
| `v` | Response | 0 |
| `-` | Response | 1 (Final) |

Der Inhalt steht grün unter dem Kopf. Empfangene Frames sind blau, gesendete rot.

## Frametypen {#types}

| Typ | Funktion |
|---|---|
| `SABM`, `SABME` | Verbindungsaufbau mit Modulo 8 (AX.25 2.0) oder Modulo 128 (AX.25 2.2) |
| `UA` | Bestätigung von `SABM`, `SABME` und `DISC` |
| `DM` | Ablehnung des Verbindungsaufbaus, oder es besteht keine Verbindung |
| `DISC` | Verbindungsabbau |
| `I` | Informationsframe, nummeriert und quittungspflichtig |
| `RR` | empfangsbereit, quittiert alle Frames bis N(R) - 1 |
| `RNR` | wie `RR`, aber nicht empfangsbereit |
| `REJ` | fordert alle Frames ab N(R) erneut an |
| `SREJ` | fordert nur den Frame N(R) erneut an (AX.25 2.2) |
| `FRMR` | Protokollfehler |
| `XID`, `TEST` | Aushandlung von Parametern, Test der Strecke |
| `UI` | Datagramm ohne Verbindung und Quittung: Baken, APRS |

Häufige `REJ` und mehrfach gesendete I-Frames mit gleichem N(S) weisen auf Übertragungsfehler oder Kollisionen hin. Bleibt ein
`SABM` unbeantwortet, empfängt dich die Gegenstation nicht, oder du empfängst ihre Antwort nicht.

Frames mit einem anderen Layer 3 als Text sind am Ende gekennzeichnet, etwa mit `NET/ROM`, `FLEXNET` oder `IP`. Was NET/ROM- und
FlexNet-Knoten einander melden, gibt Paxon lesbar aus, [APRS-Frames](page:beacon-aprs#others) dekodiert.

## Filter {#filter}

Unter **Extras › Einstellungen › Monitor** lassen sich Frametypen und Inhalte ausblenden, zum Beispiel mit **Status** alle Frames
ohne Nutzdaten. Das Beispiel daneben zeigt die Wirkung.

**Nur Rufzeichen**
:   Frames von oder an diese Rufzeichen, durch Leerzeichen getrennt. `DG1*` steht für alle Rufzeichen mit diesem Anfang; ohne
    SSID sind alle SSIDs gemeint.

**Nur Kanal**
:   Frames eines Funkkanals. **Alle Kanäle** hebt die Beschränkung auf.

Ein aktiver Filter steht in der Statuszeile des Monitors.

## Aufzeichnung {#record}

**Datei › Monitor aufzeichnen** schreibt alle Frames ungefiltert und mit Zeitstempel in eine Datei (pcapng) für
[Wireshark](https://www.wireshark.org/). Der gleiche Befehl beendet die Aufzeichnung.

Den angezeigten Text speichert **Datei › Speichern** bei gewähltem Monitor.

::: warning
Aufzeichnungen enthalten auch den Verkehr anderer Stationen. Gib sie nur gezielt weiter, etwa zur Fehlersuche an einen Sysop.
:::
