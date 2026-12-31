Das Paxon-Fenster läuft auch als Webseite in einem Desktop-Browser: [desktop.paxon.app](https://desktop.paxon.app/). Installiert wird nichts.
Bedienung und Dialoge sind die des installierten Fensters; Geräte und Verbindungen bedient der Core auf dem *Funkrechner*. Für Handy und
Tablet gibt es stattdessen die App [Paxon Remote](https://remote.paxon.app/).

## Voraussetzungen {#needs}

- Ein aktueller Desktop-Browser mit JavaScript und WebAssembly.
- Auf dem Funkrechner Paxon NT ab Version 4.0.4037. Der Core läuft dort auch [ohne Fenster](page:without-window) weiter.
- Ein Weg über `wss://`, in der Regel das [Relay](page:relay). Eine über HTTPS geladene Seite darf keine unverschlüsselten
  WebSockets (`ws://`) zu anderen Rechnern öffnen; mit einer Adresse im [lokalen Netz](page:lan) kommt daher keine Verbindung zustande.

## Zugang einrichten {#setup}

Auf dem Funkrechner:

1. Schalte [das Relay ein](page:relay#radio-computer).
2. Klicke unter **Für andere Rechner freigeben** auf **Rechner zulassen**, vergib einen Namen, zum Beispiel `browser-laptop`, und klicke auf
   **Zulassen**.
3. Übertrag die Zugangszeile `paxon://connect?…` auf den Rechner mit dem Browser.

Im Browser:

4. Öffne [desktop.paxon.app](https://desktop.paxon.app/). Der Dialog **Anderen Rechner hinzufügen** erscheint.
5. Füg die Zeile mit `Strg+V` unter **Zugangszeile** ein. Von sich aus übernimmt die Seite sie nicht aus der Zwischenablage.
6. Klicke auf **OK**. Paxon prüft die Verbindung und wechselt zum Funkrechner.

Bei den nächsten Aufrufen verbindet sich die Seite selbst mit dem zuletzt gewählten Rechner. Weitere Rechner fügst du wie im installierten
Fenster [rechts in der Menüzeile](page:working-remotely#switch) hinzu.

Die Zugangszeile lässt sich auch hinter einem `#` an die Adresse anhängen: `https://desktop.paxon.app/#paxon://connect?…`. Der Browser
überträgt diesen Teil nicht an den Webserver, und die Seite entfernt ihn sofort aus der Adresszeile.

::: warning
Die Zugangszeile enthält den Schlüssel und gewährt [vollen Zugriff](page:remote-overview#security). Gib die Adresse nie mit angehängter Zeile
weiter und leg kein Lesezeichen damit an. Jeder Browser erhält einen eigenen Zugang, damit er sich einzeln sperren lässt.
:::

## Gespeicherte Daten {#storage}

Einstellungen des Fensters, Eingabebereiche, die Liste der Rechner und deren Schlüssel liegen im lokalen Speicher des Browsers. Werden die
Websitedaten gelöscht, sind sie verloren; die Daten des Funkrechners berührt das nicht.

An einem fremden Rechner:

1. Öffne die Seite in einem privaten Fenster und schließ es nach Gebrauch.
2. Sperr den Zugang danach auf dem Funkrechner unter **Zugelassene Rechner**; siehe [Zugänge](page:manage-access#allowed).

## Schließen und Unterbrechung {#interrupted}

Die Funkverbindungen hält der Core. Sie bleiben bestehen, wenn du die Seite schließt oder neu lädst oder das Netz ausfällt, sofern der Core
[ohne Fenster weiterläuft](page:without-window). Nach einer Unterbrechung verbindet sich die Seite selbst wieder; die Konsolen zeigen dann den
inzwischen empfangenen Text. Während der Unterbrechung eingegebene Zeilen werden [nicht gesendet](page:working-remotely#interrupted).

Je Browser ist Paxon nur in einem Tab aktiv. Ein zweiter Tab bietet mit »Hier verwenden« an, das Fenster zu übernehmen; der erste gibt es dann
ab.

## Unterschiede zum installierten Fenster {#differences}

| Funktion | Im Browser |
|---|---|
| Dialoge | Rahmen innerhalb der Seite |
| [Dateien senden](page:send-files) | Dateiauswahl des Browsers oder Ziehen auf das Fenster |
| Empfangene Dateien | bleiben im Empfangsordner des Funkrechners; abholen über [»Dateien auf …«](page:working-remotely#fetch) |
| Dateien, die das Fenster speichert (Text einer Konsole, [Aufzeichnung](page:monitor#record), abgeholte Dateien) | Downloads des Browsers |
| **Einfügen** im Kontextmenü | der Browser fragt nach der Erlaubnis; `Strg+V` benötigt keine |
| Klänge | erst nach dem ersten Klick in die Seite; eine eigene Klangdatei über 1 MB bleibt nur, bis du die Seite schließt |
| Benachrichtigungen | nach Erlaubnis; der Browser fragt beim Einschalten oder bei der ersten Benachrichtigung |
| Tasten des Browsers | `Strg+W`, `Strg+N` und `Strg+T` erreichen Paxon nicht |
| Aktualisierung | entfällt; die Seite ist immer auf dem neuesten Stand und lädt für einen Core mit älterem Protokoll die dazu passende Fassung |

Nicht enthalten sind:

- ein eigener Core mit Geräten sowie das Einrichten von Diensten,
- [Sicherung](page:backup) und die Suche nach neuen Versionen,
- das Signieren mit [PGP](page:pgp); empfangene Signaturen prüft weiterhin der Funkrechner,
- das [Aktualisieren der Gegenseite](page:manage-access#update).

## Fehlersuche {#trouble}

»Der andere Rechner ist nicht zu erreichen«
:   Der Funkrechner ist ausgeschaltet oder nicht am Relay angemeldet, oder der Zugang enthält nur eine Adresse. Schalte das Relay ein, lass den
    Browser danach unter demselben Namen erneut zu und verwende die neue Zugangszeile.

»Die Zugangszeile enthält kein Relay …«; **OK** bleibt grau
:   Beim Zulassen war das Relay auf dem Funkrechner nicht eingeschaltet. Schalte es ein, lass den Browser danach unter demselben Namen erneut
    zu und verwende die neue Zugangszeile.

»Der andere Rechner kennt diesen Schlüssel nicht«
:   Der Zugang ist gesperrt oder unter demselben Namen neu erteilt worden. Lass den Browser erneut zu.

»Paxon auf dem anderen Rechner ist zu alt …«
:   Auf dem Funkrechner läuft eine Version vor 4.0.4037. Aktualisiere sie dort.

»Paxon ist schon in einem anderen Tab offen.«
:   »Hier verwenden« holt das Fenster in diesen Tab.

»Paxon ist wegen eines Fehlers stehen geblieben.«
:   »Neu laden« startet das Fenster neu. Die Funkverbindungen bestehen weiter.

Die Seite fragt bei jedem Aufruf nach einem Zugang
:   Der Browser löscht die Websitedaten beim Schließen, oder das Fenster ist ein privates.

Keine Klänge oder Benachrichtigungen
:   Klick einmal in die Seite. Prüfe in den Einstellungen des Browsers, ob die Seite Benachrichtigungen zeigen und Ton ausgeben darf.
