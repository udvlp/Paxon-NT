Diese Seite richtet einen Knoten mit einem Benutzerkanal ein. Nachbarn und weitere Funktionen folgen auf den nächsten Seiten.

## Voraussetzungen {#needs}

- Mindestens ein [geeignetes Gerät](page:paxnet-overview#channels), eingerichtet und betriebsbereit.
- Ein Rufzeichen für den Knoten. Rufzeichen mit SSID, die unter **Extras › Einstellungen** als eigene eingetragen sind, behält das
  Terminal; PaxNet nimmt sie nicht an.

## Einschalten {#switch-on}

1. Wähle **Extras › PaxNet**.
2. Trag unter **Rufzeichen (ohne SSID)** das Rufzeichen ein, zum Beispiel `DB0XYZ`.
3. Leg mit **SSID von** und **bis** den Bereich fest, auf den der Knoten hört. Mit der ersten SSID meldet er sich.
4. Kreuze **PaxNet einschalten** an.
5. Prüfe unter **Kanäle**, auf welchen Kanälen PaxNet arbeitet und ob dort **Benutzer dürfen verbinden** gesetzt ist.
6. Klicke auf **OK**.

![PaxNet mit Rufzeichen, SSID-Bereich und Sysop-Passwort](scene:paxnet)

Der Dialog zeigt den Zustand »Bereit - DB0XYZ«, sobald der Knoten läuft.

::: tip
Plane den SSID-Bereich großzügig. Der [Convers](page:convers-partners#call) belegt zu direkten Nachbarn eine zweite SSID, eine
[Mailbox](page:paxnet-local) kann eine weitere erhalten. FlexNet meldet den gesamten Bereich als ein Ziel.
:::

## Testen {#test}

PaxNet erscheint im Dialog **Verbinden** als eigener Kanal »PaxNet«.

1. Wähle **Verbindung › Verbinden**, als Kanal »PaxNet« und als Station das Rufzeichen des Knotens.
2. Am Prompt `=>` zeigt `PARMS` die Ports mit ihren Zählern, `HELP` die Befehle.
3. Prüfe den Connect von außen, über Funk oder von einer zweiten Station.

Über diesen Kanal bist du ohne Passwort [Sysop](page:paxnet-sysop#local). Er führt auch durch den Knoten hindurch: Als Station lässt sich
jedes Ziel angeben, das PaxNet kennt.

## Begrüßung und Texte {#texts}

Die Seite **Texte** enthält:

| Feld | Verwendung |
|---|---|
| **Begrüßung** | steht nach »PaxNet« und der Version in der ersten Zeile |
| **Antwort auf INFO** | Standort, Frequenzen, Betreiber |
| **Antwort auf AKTUELL** | Neuigkeiten |
| **Antwort auf HELP** | leer: Liste der Befehle |

Die Begrüßung sollte kurz sein; sie wird bei jedem Connect gesendet.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **SSID von**, **bis** | SSIDs des Knotens, 0 bis 15 |
| **Trennen nach** | Minuten ohne Verkehr bis zum Disconnect eines Benutzers, vorgegeben 30, 0 = nie |
| **Verbindungen je Station** | gleichzeitige Verbindungen einer Station, vorgegeben 16, 0 = beliebig |
| **Sysop-Passwort** | mindestens 20 Zeichen, siehe [Sysop](page:paxnet-sysop#password) |

## Fehlersuche {#trouble}

»Kein eigenes Rufzeichen für PaxNet eingetragen«
:   Das Feld **Rufzeichen (ohne SSID)** ist leer oder enthält kein gültiges Rufzeichen.

Stationen erhalten auf den Connect keine Antwort
:   Der Knoten hört nur auf die SSIDs des Bereichs. Prüfe außerdem den Zustand des Geräts und den [Monitor](page:monitor).

Stationen erhalten ein `DM`
:   Auf dem Kanal fehlt **Benutzer dürfen verbinden**, die Station steht in der [Sperrliste](page:paxnet-operation#blocked), oder sie
    hat die zulässige Zahl von Verbindungen erreicht.

Statt des Prompts antwortet das Terminal
:   Das Rufzeichen mit dieser SSID steht zugleich unter den eigenen Rufzeichen von Paxon.
