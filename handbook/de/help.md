Such dir heraus, was du siehst. Steht es nicht hier, hilft der letzte Abschnitt der Seite, um die es geht, oder
[eine Meldung an uns](page:help#report).

## Beim Verbinden {#connecting}

Es bleibt bei **Verbinde...**
:   Niemand antwortet. Sieh mit `F12` in den [Monitor](page:monitor): Kommen nur rote Zeilen, hört dich die Gegenstation
    nicht. Prüf Frequenz, Rufzeichen und SSID, danach das Gerät.

»Verbindungsfehler. Getrennt von …«
:   Zehn Versuche ohne Antwort. Dieselben Ursachen, oder die Strecke ist mitten in der Verbindung schlechter geworden.

»Besetzt. Getrennt von …«
:   Die Gegenstation hat abgelehnt: Sie ist voll, kennt die SSID nicht oder lässt dich nicht zu. Versuch es später.

»Kein Gerät vorhanden.«
:   Unter **Extras › Einstellungen › Geräte** ist keins eingetragen. Fang mit
    [Welches Gerät brauche ich?](page:choose-device) an.

»Alle Kanäle sind belegt.«
:   Trenn eine Verbindung, oder stell unter **Extras › Einstellungen › Allgemein** mehr **Kanäle** ein.

»Keine freie SSID verfügbar.«
:   Du bist mit allen angekreuzten SSIDs schon dort verbunden. Kreuz bei deinem Rufzeichen weitere an.

## Beim Gerät {#devices}

Der Grund steht unter **Extras › Einstellungen › Geräte** in der Spalte **Status**.

»Keine Schnittstelle eingetragen«
:   Öffne die **Eigenschaften** und wähl die serielle Schnittstelle.

»COM3: …« oder »/dev/ttyUSB0: …«
:   Paxon kann die Schnittstelle nicht öffnen; dahinter steht, was dein System sagt. Gibt es sie nicht, steckt der Adapter
    nicht oder heißt jetzt anders. »Zugriff verweigert« heißt unter Windows: Ein anderes Programm benutzt sie. Unter Linux
    fehlt dir [das Recht](page:devices#serial-ports).

»TNC antwortet nicht«
:   Prüf Strom, Kabel und Baudrate, und ob die Art des Geräts stimmt: Hostmode und KISS sind verschieden.

»… von einem anderen Gerät mit anderen Einstellungen belegt«
:   Zwei Geräte in Paxon benutzen dieselbe Schnittstelle mit verschiedener Baudrate. Stell beide gleich ein.

»Audiogerät … nicht gefunden«
:   Die Soundkarte fehlt oder heißt anders, siehe [Soundkarte als Modem](page:soundmodem#trouble).

»Keine Gegenstation eingetragen«, »Adresse … nicht gefunden«
:   Prüf die Adresse beim [AXUDP](page:axudp#trouble)-Gerät.

»Der Server antwortet nicht (Benutzer und Passwort prüfen)«
:   Das Programm mit der [AGWPE](page:agwpe#trouble)-Schnittstelle läuft nicht, oder es verlangt eine Anmeldung.

»Direwolf« wird nicht bereit
:   Starte Dire Wolf zuerst, und prüf, ob seine Zeile `KISSPORT` 8001 nennt. Paxon versucht es alle fünf Sekunden neu.
    Mehr dazu steht unter [Direwolf](page:direwolf#trouble).

## Im Alltag {#daily}

Umlaute sind Zeichensalat
:   Stell für diese Verbindung **Verbindung › Zeichensatz** um, siehe [Lesen und schreiben](page:reading-writing#charset).

Alles, was ich schreibe, steht zweimal da
:   Die Gegenstation schickt deine Zeilen zurück. Schalt **Verbindung › Lokales Echo** aus.

Der Monitor ist leer
:   Steht in seiner Statuszeile ein Filter? Sonst hört dein Gerät nichts.

Paxon antwortet nicht auf `//help`
:   Die andere Station gilt als Mailbox oder Digipeater. Stell ihren Typ auf **Terminal**, siehe
    [Stationen](page:stations#general).

Eine Datei kommt nicht an
:   Siehe [Dateien empfangen](page:receive-files#trouble).

## Fragen {#questions}

Kann ich Paxon 3 und Paxon NT nebeneinander benutzen?
:   Installiert ja, aber nicht zugleich am selben TNC. Siehe [Von Paxon 3 kommen](page:from-paxon3).

Was kostet Paxon NT?
:   Nichts. Es ist freie Software, der Quelltext liegt bei [GitHub](https://github.com/udvlp/Paxon-NT).

Was ist `paxon-core`?
:   Der Teil von Paxon ohne Fenster, der Geräte und Verbindungen bedient. Er startet und endet mit dem Programm; du musst dich
    nicht um ihn kümmern.

Sendet Paxon etwas ins Internet?
:   Nur, was du über [AXUDP](page:axudp) und ähnliche Geräte sendest, und, wenn du zustimmst, die Frage nach
    [neuen Versionen](page:updates).

Gibt es Paxon fürs Telefon?
:   Ja, die App Paxon Remote arbeitet mit dem Paxon auf deinem Rechner. Sie bekommt später eine eigene Seite.

## Begriffe {#glossary}

APRS
:   Positionen, Wetter und kurze Nachrichten als Bake an alle.

AX.25
:   Das Protokoll von Packet Radio: wie Pakete aussehen und wie sie bestätigt werden.

Digipeater
:   Eine automatische Station an gutem Standort, die Pakete weiterreicht. Kurz »Digi«, im Netz auch »Knoten«.

Frame
:   Ein einzelnes Paket.

HAMNET
:   Ein eigenes Netz der Funkamateure, gebaut wie das Internet, aber über Funk.

Mailbox
:   Ein Rechner, der Nachrichten für alle aufbewahrt. Auch »BBS« oder »Box«.

PTT
:   Die Taste am Mikrofon, hier: die Leitung, mit der der Rechner den Sender einschaltet.

SSID
:   Die Zahl hinter dem Rufzeichen, 0 bis 15. Sie unterscheidet mehrere Stationen desselben Funkamateurs.

Sysop
:   Der Betreiber eines Digipeaters oder einer Mailbox.

TNC
:   Ein Modem für Packet Radio, zwischen Rechner und Funkgerät.

TXDELAY
:   Die kurze Wartezeit nach dem Einschalten des Senders, bevor die Daten kommen.

## Ein Problem melden {#report}

1. Sieh unter **Info › Über** nach, welche Version du hast.
2. Speichere unter **Datei › Sicherung** ein [Diagnosepaket](page:backup#diagnosis).
3. Beschreib bei [GitHub](https://github.com/udvlp/Paxon-NT/issues), was du getan hast, was du erwartet hast und was
   geschehen ist, mit dem genauen Wortlaut der Meldung.

Häng das Diagnosepaket dort nicht an: Rufzeichen und Adressen darin könnte jeder lesen. Sag nur, dass du es hast.
