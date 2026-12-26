Paxon sagt dir, wenn es eine neue Version gibt, und installiert sie auf Wunsch gleich. Deine Einstellungen, Stationen und Texte
bleiben dabei, wie sie sind.

## Von selbst nachsehen lassen {#automatic}

Beim ersten Start fragt Paxon, ob es bei jedem Start und dann stündlich nachsehen darf. Ändern kannst du das unter
**Extras › Einstellungen › Erweitert** mit **Regelmäßig nachsehen, ob es eine neue Version von Paxon gibt**.

Paxon fragt dazu bei GitHub nach, wo die Versionen liegen. GitHub erfährt deine IP-Adresse und deine Version von Paxon, sonst
nichts.

## Jetzt nachsehen {#now}

1. Wähle **Info › Nach Updates suchen**.
2. Gibt es etwas Neues, klicke auf **Ja**.
3. Paxon lädt die neue Version, beendet sich, installiert sie und startet wieder. Verbindungen werden dabei getrennt.

Je nach Paket geht der letzte Schritt etwas anders:

| Installiert mit | Was geschieht |
|---|---|
| Windows-Installationsprogramm, macOS, AppImage | Paxon macht alles selbst |
| Linux-Pakete | dein System fragt nach deinem Passwort |
| ZIP oder tar.gz | die Seite zum Herunterladen öffnet sich, auspacken musst du selbst |

## Was ist neu? {#whats-new}

Alle Änderungen stehen auf der Seite der
[Versionen](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.de.md). Welche du hast, zeigt **Info › Über**.

## Es klappt nicht? {#trouble}

»Die Suche nach einer neuen Version ist fehlgeschlagen«
:   Meist fehlt gerade das Internet, oder eine Firewall lässt Paxon nicht hinaus. Paxon versucht es später wieder.

»Paxon NT … konnte nicht heruntergeladen werden«
:   Versuch es noch einmal, oder lade das Paket von Hand herunter und [installiere](page:install) es darüber.
