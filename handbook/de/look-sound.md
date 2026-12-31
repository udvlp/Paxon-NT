Schrift, Farben, Klänge und Benachrichtigungen gelten für das Fenster und sind unabhängig von Geräten und Verbindungen.

## Schrift und Farben {#display}

**Extras › Einstellungen › Anzeige**:

![Die Seite »Anzeige« der Einstellungen](scene:display)

**Schriftgröße**
:   75 bis 300 Prozent für Konsole, Eingabebereich und Monitor, auch mit `Strg` und `+` oder `-`.

**Moderne Schrift**
:   Skalierbare Schrift; ohne Häkchen die Rasterschrift von Paxon 3.

**Erscheinungsbild**
:   **Hell**, **Dunkel** oder **Wie das System**.

Die Farben sind für **Ausgabe**, **Eingabe** und **Monitor** getrennt einstellbar, **Beispiel** zeigt eine Vorschau.
**Standardfarben** stellt die Vorgaben wieder her.

## Befehlsleiste {#toolbar}

**Ansicht › Befehlsleiste** legt die Beschriftung fest: **Text rechts**, **Text unten** oder **Nur Symbole**.

## Klänge {#sounds}

**Extras › Einstellungen › Klänge**:

![Die Seite »Klänge« der Einstellungen](scene:sounds)

1. Wähle unter **Ereignis** den Anlass, zum Beispiel »Verbindung: Hergestellt (ankommend)«.
2. Wähle den **Klang**: **keiner**, **PC-Lautsprecher** oder **Wave-Datei**.

Die Zuordnung aller Klänge bildet ein **Schema**, das sich mit **Speichern** und **Laden** sichern und austauschen lässt.
Abweichende Klänge je Station stehen in der [Stationsdatenbank](page:stations#own).

## Benachrichtigungen {#notifications}

**Wenn Paxon nicht vorn ist** auf derselben Seite schaltet je Ereignis eine Benachrichtigung des Betriebssystems ein:
Verbindungen, Trennungen, Verbindungsfehler, `//ring`, empfangener Text und Dateiübertragungen. Vorgegeben ist sie bei ankommenden
Verbindungen und bei `//ring`. Ein Klick darauf zeigt den Kanal.

Unter Linux ist der Benachrichtigungsdienst des Desktops nötig; macOS fragt einmal, ob Paxon Mitteilungen anzeigen darf.

Es erscheint keine Benachrichtigung
:   Prüfe in den Systemeinstellungen die Berechtigung für Paxon und den Modus »Nicht stören«.

## Screenreader {#screen-reader}

::: since 4.0.4070
Das Fenster und alle Dialoge lassen sich mit einem Screenreader lesen und bedienen: unter Linux über AT-SPI, unter macOS über
VoiceOver, unter Windows über UI Automation, zum Beispiel mit NVDA oder der Sprachausgabe. Solange Paxon vorn ist, liest er neuen Text
des angezeigten Kanals vor, den Monitor nicht. Einzuschalten ist in Paxon nichts. Im Browser geht das nicht.
:::
