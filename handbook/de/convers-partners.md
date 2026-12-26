Ein Partner ist der Convers-Server eines anderen Knotens. Über den Link tauschen beide Server Teilnehmer, Themen und Texte aller Kanäle aus.

![Drei verbundene Server und ein zweiter Weg, der eine Schleife ergäbe](drawing:convers)

## Partner eintragen {#add}

Stimme den Link mit dem Betreiber der Gegenseite ab und trag ihn unter **Extras › PaxNet** auf der Seite **Convers** ein, je Partner eine Zeile:

![Zwei Partner, einer über AX.25 und einer über TCP](scene:convers-partners)

| Zeile | Link |
|---|---|
| `DB0ABC` | über AX.25, PaxNet wählt den Weg wie bei einem Connect |
| `2:DB0NET DB0DIG` | auf Port 2 über den Digipeater DB0DIG |
| `convers.example.org:3600` | über TCP; ohne Portangabe 3600 |

Der Sysop trägt Partner auch im Convers ein: `/links + 2:DB0ABC` und `/links - DB0ABC`.

## Rufzeichen des Links {#call}

Zwischen direkten Nachbarn besteht bereits die Verbindung für FlexNet oder NET/ROM. Für den Convers ist ein zweites Rufzeichenpaar nötig:
PaxNet benutzt die höchste freie SSID seines Bereichs. **SSID von** und **bis** müssen daher mindestens zwei SSIDs umfassen. Die Gegenseite
sieht den Connect von diesem Rufzeichen.

## Gegenseite {#other-side}

| Software | Eintrag |
|---|---|
| PaxNet | DB0XYZ als Partner; beide Seiten rufen, der zweite Link entfällt |
| (X)NET | DB0XYZ als Link im Convers-Server; erprobt über AX.25 in beiden Richtungen |
| conversd | Server `db0xyz` als erlaubter Link; erprobt über TCP |

Über TCP baut immer PaxNet die Verbindung auf und nimmt selbst keine an. Zwei Knoten mit PaxNet verbinden sich deshalb über AX.25, zum
Beispiel auf einer AXUDP-Strecke. Der Name des Servers ist das Rufzeichen in Kleinbuchstaben.

## Aufbau des Verbunds {#topology}

Zwischen zwei Servern darf es nur einen Weg geben. Erkennt PaxNet eine Schleife, trennt es den Link und versucht ihn erst nach 30 Minuten
erneut. Ein Ersatzweg lässt sich deshalb nicht parallel eintragen; ändere bei einem Ausfall die Zeile.

## Verhalten {#behaviour}

- PaxNet ruft einen Partner 15 Sekunden nach dem Start, bei AX.25 eine der beiden Seiten erst nach 75 Sekunden, damit sich die Connects nicht
  kreuzen.
- Nach einem Fehlschlag folgt der nächste Versuch nach 75 Sekunden; der Abstand verdoppelt sich bis zu einer Stunde.
- Partner sind unabhängig von **Benutzer dürfen verbinden** zugelassen.
- Links über TCP werden nach einem Neustart neu aufgebaut.

## Fehlersuche {#trouble}

`/links` zeigt den Zustand der Links, dem Sysop auch die Partner ohne Link.

Der Link kommt nicht zustande
:   Prüfe den Weg mit einem Connect vom Prompt aus zum Partner. Über TCP sperrt möglicherweise die Gegenseite einen unbekannten Server.

Der Partner erscheint als Benutzer am Prompt
:   Auf einer Seite fehlt der Eintrag.

Zu einem direkten Nachbarn bleibt der Link aus
:   PaxNet hat nur eine SSID, oder alle weiteren sind mit `LOCAL` belegt.

Der Link trennt sich nach kurzer Zeit, dann 30 Minuten Pause
:   Es besteht ein zweiter Weg zum selben Server. `/hosts db0abc` zeigt ihn.
