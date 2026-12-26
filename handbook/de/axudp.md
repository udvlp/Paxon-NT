AXUDP überträgt AX.25-Frames in UDP-Datagrammen über Internet oder HAMNET. Jedes Gerät bildet eine Strecke zu einer Gegenstation,
in der Regel einem Digipeater.

## Geeignete Gegenstationen {#hardware}

| Software der Gegenstation | Hinweis |
|---|---|
| (X)NET | erprobt mit 1.39 |
| LinBPQ und BPQ32 | erprobt; Eintrag beim Betreiber mit `MAP` |
| FlexNet32 | erprobt, mit dem AXUDP-Treiber |
| `ax25ipd` unter Linux | |
| Paxon NT und Paxon 3 | direkte Strecke zwischen zwei Terminals |

## Voraussetzungen {#needs}

Der Betreiber der Gegenstation muss die Strecke bei sich eintragen. Auszutauschen sind:

| Angabe der Gegenstation | Deine Angabe |
|---|---|
| Adresse, zum Beispiel `axudp.example.org` | Rufzeichen mit SSID |
| UDP-Port, üblich 10093 | UDP-Port, sofern verlangt |
| | feste Adresse oder dynamischer DNS-Name, sofern verlangt |

Viele Digipeater lernen die Absenderadresse selbst; dann entfällt die eigene Adresse.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AXUDP`.
2. Trag unter **Gegenstation (Adresse oder Name)** Adresse und Port ein.
3. Der lokale Port bleibt 10093, sofern nichts anderes vereinbart ist.
4. Gib als Bezeichnung das Rufzeichen des Digipeaters ein; sie erscheint im Dialog **Verbinden**.
5. Klicke auf **OK** und dann auf **Übernehmen**.

![Die Eigenschaften eines AXUDP-Geräts](scene:axudp)

## Router und Firewall {#router}

Paxon sendet alle 25 Sekunden ein leeres Datagramm, damit die NAT-Zuordnung im Router bestehen bleibt. Für abgehende Verbindungen
genügt das in der Regel.

![Zwei Rechner hinter Routern, und wo welche Adresse hingehört](drawing:axudp)

Soll die Gegenstation dich jederzeit erreichen, ist im Router eine Portweiterleitung von UDP 10093 auf den Rechner nötig, dazu eine
Freigabe in dessen Firewall.

## Mehrere Gegenstationen {#several}

Jede Gegenstation erhält ein eigenes Gerät. Alle können denselben lokalen Port benutzen; die Zuordnung erfolgt nach der
Absenderadresse.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **UDP-Port der Gegenstation** | Zielport |
| **Lokaler UDP-Port** | Empfangsport, bei der Gegenstation als Zielport einzutragen; unter 1024 (etwa 93) ist unter Linux eine [Berechtigung](page:ipkiss#rights) nötig |
| **Keepalive-Intervall in Sekunden (0 = aus)** | Abstand der leeren Datagramme zum Offenhalten der NAT-Zuordnung |

## Fehlersuche {#trouble}

**Bereit**, aber keine Antwort
:   Der Status sagt nur, dass der Socket geöffnet ist. Zeigt der Monitor ausschließlich gesendete Frames, fehlt der Eintrag bei
    der Gegenstation, oder Adresse und Port stimmen dort nicht.

»Adresse … nicht gefunden«
:   Der Name lässt sich nicht auflösen: Schreibweise oder Netzzugang prüfen.

»Ein anderes Gerät hat schon die Gegenstation …«
:   Zwei Geräte haben dieselbe Gegenstation und denselben lokalen Port.

»Datagramme mit falscher Prüfsumme (FCS) verworfen«
:   Am Port treffen Daten ein, die kein AXUDP sind. Vereinzelt ist das unkritisch.

::: warning
AXUDP kennt keine Authentifizierung. Paxon akzeptiert nur Datagramme von der eingetragenen Adresse, Absenderadressen lassen sich
aber fälschen.
:::
