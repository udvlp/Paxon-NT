Paxon kann bei GitHub nach neuen Versionen suchen und sie installieren. Einstellungen und Daten bleiben dabei erhalten.

## Automatische Suche {#automatic}

Nach Zustimmung beim ersten Start fragt Paxon bei jedem Start und danach stündlich nach. Die Einstellung heißt
**Regelmäßig nachsehen, ob es eine neue Version von Paxon gibt** und steht unter **Extras › Einstellungen › Erweitert**.

Die Anfrage geht an `api.github.com`. GitHub erfährt dabei IP-Adresse, Zeitpunkt und Programmversion (`User-Agent: Paxon-NT/…`), sonst
nichts.

Eine neue Version erscheint als hervorgehobene Schaltfläche mit ihrer Nummer in der Menüzeile, links neben dem Rechner. Ein Klick darauf
lädt sie herunter, installiert sie und startet Paxon neu. Bestehende Verbindungen nimmt es danach wieder auf. Bei ZIP und `tar.gz` öffnet
der Klick die Download-Seite.

## Suche von Hand {#now}

Die Suche von Hand fragt GitHub auch dann, wenn die automatische abgeschaltet ist.

1. Wähle **Info › Nach Updates suchen**.
2. Bestätige die Installation einer gefundenen Version mit **Ja**.
3. Paxon lädt sie, installiert sie und startet neu. Bestehende Verbindungen nimmt es danach wieder auf wie nach dem
   [Beenden](page:connecting#quit).

| Paket | Installation |
|---|---|
| Windows-Installationsprogramm | durch Paxon; Windows fragt nach Administratorrechten |
| macOS, AppImage | durch Paxon |
| Linux-Pakete | durch Paxon, nach Eingabe des Administratorpassworts |
| ZIP, `tar.gz` | von Hand; Paxon öffnet die Download-Seite |

## Prüfung des Downloads {#check}

Paket und `SHA256SUMS.txt` stammen aus demselben Release auf GitHub. Installiert wird nur bei passender Prüfsumme, unter Windows außerdem
nur mit gültiger Signatur desselben Herausgebers wie beim installierten Programm.

*Linux-Pakete*
:   Das System fragt über `pkexec` nach dem Passwort. Danach lädt `paxon-core` mit root-Rechten die Pakete `paxon-core` und `paxon`, prüft
    sie und installiert sie mit der Paketverwaltung. Vor dem Neustart fragt Paxon nach.

*AppImage*
:   Heißt die Datei wie im Release (`Paxon-<Version>-x86_64.AppImage`), trägt auch die neue ihren Namen aus dem Release. Eine umbenannte
    behält ihren Namen.

Läuft Paxon im Hintergrund oder ohne Fenster, wird auch dieser Teil ersetzt und neu gestartet.

## Änderungen {#whats-new}

Alle Änderungen stehen im [Änderungsprotokoll](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.de.md). Die installierte
Version zeigt **Info › Über**.

## Fehlersuche {#trouble}

»Die Suche nach einer neuen Version ist fehlgeschlagen«
:   Keine Verbindung zu GitHub, etwa wegen fehlenden Internetzugangs oder einer Firewall. Paxon wiederholt die Suche.

»Paxon NT … kann von hier aus nicht installiert werden, weil …«
:   Unter Linux fehlt `pkexec` oder in der Sitzung ein polkit-Agent, der nach dem Passwort fragt. Installiere die Pakete von Hand.

»Paxon NT … konnte nicht heruntergeladen werden«
:   Lade das Paket von Hand und [installiere](page:install) es über die vorhandene Version.
