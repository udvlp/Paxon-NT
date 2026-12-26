Paxon kann bei GitHub nach neuen Versionen suchen und sie installieren. Einstellungen und Daten bleiben dabei erhalten.

## Automatische Suche {#automatic}

Nach Zustimmung beim ersten Start fragt Paxon bei jedem Start und danach stündlich nach. Die Einstellung heißt
**Regelmäßig nachsehen, ob es eine neue Version von Paxon gibt** und steht unter **Extras › Einstellungen › Erweitert**.

Übertragen werden dabei nur IP-Adresse und Programmversion.

## Suche von Hand {#now}

1. Wähle **Info › Nach Updates suchen**.
2. Bestätige die Installation einer gefundenen Version mit **Ja**.
3. Paxon lädt sie, prüft die Prüfsumme, installiert sie und startet neu. Bestehende Verbindungen werden getrennt.

| Paket | Installation |
|---|---|
| Windows-Installationsprogramm, macOS, AppImage | durch Paxon |
| Linux-Pakete | durch Paxon, nach Eingabe des Administratorpassworts |
| ZIP, `tar.gz` | von Hand; Paxon öffnet die Download-Seite |

## Änderungen {#whats-new}

Alle Änderungen stehen im [Änderungsprotokoll](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.de.md). Die installierte
Version zeigt **Info › Über**.

## Fehlersuche {#trouble}

»Die Suche nach einer neuen Version ist fehlgeschlagen«
:   Keine Verbindung zu GitHub, etwa wegen fehlenden Internetzugangs oder einer Firewall. Paxon wiederholt die Suche.

»Paxon NT … konnte nicht heruntergeladen werden«
:   Lade das Paket von Hand und [installiere](page:install) es über die vorhandene Version.
