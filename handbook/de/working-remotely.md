Nach dem Hinzufügen eines Funkrechners arbeitet das Fenster mit dem dortigen Core. Bedienung und Dialoge entsprechen dem lokalen Betrieb;
Abweichungen gibt es bei Dateien, mehreren Fenstern und unterbrochener Verbindung.

## Rechner wechseln {#switch}

Der Name rechts in der Menüzeile öffnet die Liste der Rechner. Über die Tastatur öffnet sie `Strg` mit der Taste links neben der `1`.

![Die Liste der Rechner in der Menüzeile](scene:computers)

- Der erste Eintrag ist der eigene Rechner, erkennbar am Zusatz »(lokal)«.
- Ein Bildschirm neben dem Namen steht für den eigenen, eine Weltkugel für einen anderen Rechner.
- Der Punkt am Symbol ist bei bestehender Verbindung grün, sonst rot.
- Der Hinweistext nennt Version, Betriebsart, Laufzeit, Zahl der Fenster sowie Adresse und Anmeldung am Relay.

Beim Wechsel bleiben die Funkverbindungen beider Rechner bestehen, sofern der Core dort
[ohne Fenster weiterläuft](page:without-window). Beim nächsten Start verbindet sich Paxon mit dem zuletzt gewählten Rechner.
Die Listen im Dialog **Verbinden** führt das Fenster für jeden Rechner getrennt.

## Dateien senden {#send}

[Dateien senden](page:send-files) wählt Dateien auf dem Laptop. Paxon lädt sie zuerst auf den Funkrechner; die Statuszeile zeigt den
Fortschritt. Anschließend beginnt die Übertragung über Funk. Eine unterbrochene Verbindung zum Laptop wirkt sich ab diesem Zeitpunkt nicht
mehr auf sie aus. Trennt die Gegenstation während des Hochladens, sendet Paxon die Datei nicht und meldet es.

## Dateien abholen {#fetch}

Empfangene Dateien liegen auf dem Funkrechner. »Dateien auf …« im Menü **Datei** zeigt dessen Ordner, beginnend mit dem Empfangsordner:

1. Wähle die Datei; mit **Übergeordneter Ordner** erreichst du die übrigen Ordner und Laufwerke.
2. Klicke auf **Herunterladen** und wähle den Speicherort auf dem Laptop.

![Der Empfangsordner des Funkrechners](scene:computer-files)

Schlüsseldateien lassen sich nicht herunterladen. Dieselbe Ansicht erscheint, wenn du in den Einstellungen einen Ordner wählst, da dieser auf
dem Funkrechner liegt.

## Mehrere Fenster {#windows}

Mehrere Fenster können gleichzeitig mit einem Core arbeiten, etwa eines am Funkrechner und eines auf dem Laptop. Alle zeigen dieselben
Verbindungen, Konsolen und Einstellungen; gesendeter Text erscheint überall. Der Eingabebereich gehört dem jeweiligen Fenster.

Ändern zwei Fenster die Einstellungen gleichzeitig, gilt die erste Änderung. Das andere Fenster meldet, von welchem Rechner sie stammt, und
übernimmt den neuen Stand; wiederhole die eigene Änderung dann.

Auf demselben Rechner öffnet ein weiterer Programmstart nur dann ein zweites Fenster, wenn unter **Betrieb ohne Fenster** die Option
**Ein weiterer Start öffnet ein weiteres Fenster mit denselben Verbindungen** eingeschaltet ist.

## Unterbrochene Verbindung {#interrupted}

Reißt die Verbindung zum Funkrechner ab, erscheint nach drei Sekunden ein Hinweis über den Konsolen:

![Hinweis auf die unterbrochene Verbindung zum Funkrechner](scene:link-lost)

- Paxon verbindet selbst neu, zuletzt alle zehn Sekunden. **Jetzt versuchen** löst einen Versuch sofort aus.
- **Auf diesem Rechner arbeiten** wechselt zum lokalen Core.
- Funkverbindungen und laufende Übertragungen setzt der Funkrechner unterdessen fort. Nach dem Wiederverbinden zeigen die Konsolen den
  inzwischen empfangenen Text.
- Während der Unterbrechung eingegebene Zeilen werden nicht gesendet, auch nicht nachträglich. Der Hinweis nennt ihre Anzahl.

Ist der Funkrechner beim Programmstart nicht erreichbar, wiederholt Paxon den Versuch, solange die Rückfrage geöffnet ist.
**Auf diesem Rechner arbeiten** startet stattdessen den lokalen Core.

## Einschränkungen {#limits}

- Dienste richtest du am Funkrechner selbst ein, nicht vom Laptop aus. Zu den Zugängen siehe
  [Zugelassene Rechner](page:manage-access#allowed).
- **Datei › Sicherung** erfasst nur den eigenen Rechner. Den Funkrechner sicherst du dort oder mit
  [`paxon-core --backup`](page:server#backup).
- Klänge und Benachrichtigungen gibt jedes Fenster nach seinen eigenen Einstellungen aus.

## Fehlersuche {#trouble}

Die Verbindung bricht wiederholt ab
:   Prüfe WLAN und Energiesparfunktionen beider Rechner. Der Funkrechner darf nicht in den Ruhezustand wechseln.

»… kennt diesen Rechner nicht mehr«
:   Der Schlüssel wurde gesperrt oder ersetzt. Lass den Rechner dort erneut zu und trag die neue Zugangszeile mit
    **Neuen Zugang eintragen** ein.

»Paxon auf dem anderen Rechner ist zu alt …«
:   Die Funktion erfordert eine neuere Version auf dem Funkrechner; siehe [Gegenseite aktualisieren](page:manage-access#update).
