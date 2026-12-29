In der Voreinstellung endet Paxon mit dem letzten Fenster. Für abgesetzten oder unbeaufsichtigten Betrieb lässt sich der Core davon
unabhängig betreiben.

## Betriebsart festlegen {#modes}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Für andere Rechner freigeben**.
2. Wähle auf der Seite **Betrieb ohne Fenster** eine der vier Betriebsarten.
3. Klicke auf **OK** oder **Übernehmen**.

![Die Seite »Betrieb ohne Fenster« mit den vier Betriebsarten](scene:without-window)

**nur, solange ein Fenster offen ist**
:   Voreinstellung. Beim Beenden speichert Paxon offene Verbindungen und setzt sie beim nächsten Start fort, sofern die Gegenstation den
    Link noch hält. Ist [PaxNet](page:paxnet-overview) eingeschaltet, läuft der Core bis zur Abmeldung weiter.

**nach dem Schließen weiter, bis du dich abmeldest**
:   Der Core bleibt nach dem letzten Fenster im Hintergrund aktiv. Ein neues Fenster übernimmt die bestehenden Verbindungen.

**ab deiner Anmeldung, auch ohne Fenster (Dienst für dich)**
:   Der Core startet mit der Anmeldung und verwendet Einstellungen, Rechte und Soundkarte deines Benutzerkontos.

**ab dem Rechnerstart, auch ohne Anmeldung (Dienst des Rechners)**
:   Der Core startet mit dem System. Diese Betriebsart eignet sich für einen Funkrechner, an dem sich niemand anmeldet.

»Jetzt« zeigt darunter die aktuelle Betriebsart, die Laufzeit und die Zahl der Fenster. Beim Wechsel zwischen den Betriebsarten
entfernt Paxon den bisherigen Dienst; dessen Daten bleiben erhalten.

## Dienst für dich {#user-service}

| System | Umsetzung |
|---|---|
| Linux | systemd-Unit `paxon-core.service` des Benutzers |
| macOS | LaunchAgent `app.paxon.core`, in den Systemeinstellungen unter den Anmeldeobjekten |
| Windows | Aufgabe bei der Anmeldung |

systemd beendet Dienste eines Benutzers mit dessen letzter Sitzung. Soll der Core darüber hinaus laufen, führe
`loginctl enable-linger` aus.

## Dienst des Rechners {#system-service}

Die Einrichtung erfordert Administratorrechte. Der Dienst arbeitet unter einem eigenen Konto und übernimmt Einstellungen, Stationen und
Texte in seinen Datenordner:

| System | Datenordner | Zugriff für Fenster dieses Rechners |
|---|---|---|
| Linux | `/var/lib/paxon` | Mitglieder der Gruppe `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | Mitglieder der Gruppe `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | der Benutzer, der den Dienst eingerichtet hat |

Unter Linux und macOS nimmt Paxon dein Konto in die Gruppe auf; das wirkt nach erneuter Anmeldung. Der Empfangsordner und der Ordner der
Fernsteuerbefehle liegen beim Dienst ebenfalls im Datenordner (`received` für empfangene Dateien).

Hat der Dienst noch Daten von einer früheren Einrichtung, fragt Paxon, ob die jetzigen an ihre Stelle treten. Die ersetzten bleiben im
Unterordner `before <Datum>` des Datenordners, auch die Schlüssel anderer Rechner; der Dienst kennt diese dann nicht mehr.

Ein Fenster mit der Standard-Einstellungsdatei arbeitet danach mit dem laufenden Dienst, statt einen eigenen Core zu starten. Unter Windows heißt
der Dienst `PaxonCore`, läuft unter `LocalService` und erhält die Firewallregel »Paxon NT Core« für private Netze und Domänennetze.

::: warning
Unter macOS erhält ein Dienst des Rechners keinen Zugriff auf das Mikrofon. Mit dem [Soundmodem](page:soundmodem) ist dort
**ab deiner Anmeldung, auch ohne Fenster** erforderlich. Unter Linux greift der Dienst direkt über ALSA auf die Soundkarte zu; belegt sie
eine Desktop-Sitzung, wähle ebenfalls den Dienst für dein Konto.
:::

Die Einrichtung ist nur mit der Standard-Einstellungsdatei möglich, nicht in einem mit `--config` gestarteten Fenster und nicht aus einem
AppImage.

## Rückfrage beim Beenden {#exit}

Endet der Core mit dem Fenster und besteht noch eine Verbindung, fragt Paxon beim Schließen nach:

- **Im Hintergrund weiterlaufen** hält die Verbindungen ohne Fenster.
- **Beenden** speichert sie für den nächsten Start.

**Nicht mehr fragen** übernimmt die Antwort dauerhaft. Beim Weiterlaufen im Hintergrund entspricht das der zweiten Betriebsart.

## Core beenden {#stop}

**Paxon ganz beenden** auf derselben Seite beendet den Core und alle Fenster, auch die auf anderen Rechnern verlieren ihre Verbindung.
Ein eingerichteter Dienst startet mit der nächsten Anmeldung oder dem nächsten Rechnerstart wieder.

## Fehlersuche {#trouble}

»Dein Benutzerkonto darf nicht mit ihm arbeiten«
:   Das Konto gehört nicht zur Gruppe des Dienstes, oder du hast dich nach der Aufnahme noch nicht neu angemeldet.

Der Dienst startet nicht
:   Die Ursache steht in `paxon-core.log` im Datenordner, unter Linux auch in `journalctl -u paxon-core`, unter macOS im System-Protokoll,
    unter Windows in der Ereignisanzeige unter der Quelle `PaxonCore`. Dort stehen auch abgewiesene Verbindungen.

Der serielle Port ist im Dienst nicht zugänglich
:   Unter Linux muss das Konto `paxon` zur Gruppe des Geräts gehören, meist `dialout`: `sudo usermod -aG dialout paxon`, danach
    `sudo systemctl restart paxon-core`.
