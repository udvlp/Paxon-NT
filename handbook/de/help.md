Meldungen und häufige Fehlerbilder mit ihren Ursachen. Gerätespezifisches steht am Ende der jeweiligen Geräteseite.

## Verbindungsaufbau {#connecting}

**Verbinde...** ohne Ergebnis
:   Der `SABM` bleibt unbeantwortet. Prüfe im [Monitor](page:monitor), ob du die Gegenstation empfängst, danach Frequenz, Ablage,
    Rufzeichen mit SSID, PTT und Hub.

»Verbindungsfehler. Getrennt von …«
:   Die Versuche sind abgelaufen, weil die Gegenstation nicht mehr quittiert hat.

»Besetzt. Getrennt von …«
:   Die Gegenstation hat mit `DM` abgelehnt: kein freier Kanal, unbekannte SSID oder Zugang gesperrt.

»Kein Gerät vorhanden.«
:   Unter **Extras › Einstellungen › Geräte** ist kein Gerät eingetragen, siehe [Geräteauswahl](page:choose-device).

»Alle Kanäle sind belegt.«
:   Trenne eine Verbindung oder erhöhe unter **Extras › Einstellungen › Allgemein** die Zahl der **Kanäle**.

»Keine freie SSID verfügbar.«
:   Mit allen freigegebenen SSIDs bestehen bereits Verbindungen zu dieser Gegenstation. Gib beim Rufzeichen weitere frei.

## Geräte {#devices}

Die Ursache steht unter **Extras › Einstellungen › Geräte** in der Spalte **Status**.

»Keine Schnittstelle eingetragen«
:   Wähle in den **Eigenschaften** die serielle Schnittstelle.

»COM3: …« oder »/dev/ttyUSB0: …«
:   Die Schnittstelle lässt sich nicht öffnen; dahinter steht die Meldung des Betriebssystems. Entweder fehlt sie, ein anderes
    Programm belegt sie (Windows: »Zugriff verweigert«), oder unter Linux fehlt die [Berechtigung](page:devices#serial-ports).

»TNC antwortet nicht«
:   Prüfe Versorgung, Kabel, Baudrate und ob die Geräteart zur Firmware des TNC passt.

»… von einem anderen Gerät mit anderen Einstellungen belegt«
:   Zwei Geräte benutzen dieselbe Schnittstelle mit verschiedener Baudrate.

»Audiogerät … nicht gefunden«
:   Die Soundkarte fehlt oder hat einen anderen Namen, siehe [Soundmodem](page:soundmodem#trouble).

»Keine Gegenstation eingetragen«, »Adresse … nicht gefunden«
:   Prüfe die Adresse des [AXUDP](page:axudp#trouble)-Geräts.

»Der Server antwortet nicht (Benutzer und Passwort prüfen)«
:   Der [AGWPE](page:agwpe#trouble)-Server läuft nicht oder verlangt eine Anmeldung.

»Direwolf« wird nicht bereit
:   Dire Wolf läuft nicht, oder sein `KISSPORT` stimmt nicht mit dem eingetragenen Port überein, siehe
    [Direwolf](page:direwolf#trouble).

## Betrieb {#daily}

Umlaute werden falsch dargestellt
:   Stell für die Verbindung **Verbindung › Zeichensatz** um, siehe [Zeichensatz](page:reading-writing#charset).

Eigener Text erscheint doppelt
:   Die Gegenstation sendet ein Echo. Schalte **Verbindung › Lokales Echo** aus.

Der Monitor bleibt leer
:   Prüfe den Filter in seiner Statuszeile, danach Rauschsperre, Pegel und Schnittstelle des Geräts.

`//help` bleibt unbeantwortet
:   Die Gegenstation ist als Mailbox oder Digipeater eingestuft. Setz ihren Typ auf **Terminal**, siehe
    [Stationen](page:stations#general).

Eine Datei wird nicht empfangen
:   Siehe [Dateien empfangen](page:receive-files#trouble).

## Allgemeine Fragen {#questions}

Parallelbetrieb mit Paxon 3
:   Beide Programme können installiert sein und gleichzeitig laufen, aber nicht dieselbe Schnittstelle benutzen. Siehe
    [Umstieg von Paxon 3](page:from-paxon3).

Lizenz
:   Paxon NT ist freie Software, der Quelltext liegt auf [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   Der Prozess, der Geräte und Verbindungen bedient. Er startet und endet mit dem Programm.

Datenübertragung ins Internet
:   Nur über Geräte wie [AXUDP](page:axudp) und, nach Zustimmung, bei der Suche nach [neuen Versionen](page:updates).

Mobilgeräte
:   Die App Paxon Remote bedient ein Paxon auf einem anderen Rechner.

## Abkürzungen {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying. AFSK tastet NF-Töne um (300 und 1200 Bit/s), FSK nach G3RUH direkt den Träger (9600 Bit/s).

DAMA
:   Demand Assigned Multiple Access: Der Digipeater teilt den Stationen per Polling den Kanal zu.

DCD
:   Data Carrier Detect, die Erkennung eines belegten Kanals.

FEC
:   Vorwärtsfehlerkorrektur, bei Packet Radio FX.25 und IL2P.

FRACK, T1
:   Wartezeit auf eine Quittung bis zur Wiederholung.

HAMNET
:   IP-Netz der Funkamateure auf eigenen Funkstrecken.

Maxframe
:   Höchstzahl unquittierter I-Frames.

Persistenz, Slottime
:   Kanalzugriff nach p-Persistenz: Bei freiem Kanal wird mit der Wahrscheinlichkeit (Persistenz + 1) / 256 gesendet, sonst nach einer
    Slottime neu entschieden.

SRTT
:   Smoothed Round Trip Time, geglättete Umlaufzeit; Paxon leitet daraus T1 ab.

TXDELAY, TXTAIL
:   Vorlauf zwischen Tasten und erstem Frame, Nachlauf nach dem letzten.

## Fehler melden {#report}

1. Notiere die Version unter **Info › Über**.
2. Speichere unter **Datei › Sicherung** ein [Diagnosepaket](page:backup#diagnosis).
3. Beschreibe auf [GitHub](https://github.com/udvlp/Paxon-NT/issues) Ablauf, erwartetes und tatsächliches Verhalten sowie den
   genauen Wortlaut der Meldung.

Das Diagnosepaket enthält Rufzeichen und Adressen und gehört nicht in eine öffentliche Meldung. Erwähne nur, dass es vorliegt.
