[English](README.md)

# Paxon NT – Packet-Radio-Terminal

Paxon NT ist ein Packet-Radio-Terminal für Linux, macOS und Windows, geschrieben in Rust. Es
löst [Paxon 3.20](https://github.com/udvlp/Paxon) vollständig ab, den seit 1996 in Delphi 7
geschriebenen Vorgänger für Windows. Funktionen, Einstellungen und Dateien von Paxon bleiben
erhalten, und auf jedem System sieht es aus wie Paxon unter Windows 11. Neu ist PaxNet, ein
Knoten (Digipeater) mit FlexNet, NET/ROM und Convers, der auch auf einem Raspberry Pi oder
einem Server ohne Desktop läuft ([PAXNET.de.md](PAXNET.de.md)).

Das [Handbuch](https://paxon.app/handbuch/) führt von der Installation zur ersten Verbindung und
erklärt jeden Teil des Programms. Was in jeder Version neu ist, steht im
[Änderungsprotokoll](CHANGELOG.de.md).

<img src="resources/screenshots/main-de.png" width="700"
  alt="Das Hauptfenster von Paxon NT: eine Verbindung zu einem Knoten, der Eingabebereich, die Kanalleiste und der Monitor">

* **Version:** 4.0.4057 (setzt Paxon 3.20 fort)
* **Plattformen:** Windows (x64; Windows 7 SP1 und neuer als 32-Bit-Ausgabe), macOS
  (Universal), Linux (x64, arm64, 32-Bit-x86 und 32-Bit-ARM); keine Administratorrechte nötig
* **Sprache:** Rust, eigene, in Software gezeichnete Widget-Schicht (dieselben Pixel auf jedem System)
* **Lizenz:** [MIT](LICENSE.md)

Die Benutzeroberfläche gibt es auf Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch.

Releases für Windows (x64 und Windows 7 32-Bit-x86: Installer und `.zip`), macOS
(Universal-`.dmg`) und Linux (x64 und arm64: `.deb`, `.rpm`, Arch-Paket, AppImage und
`.tar.gz`; 32-Bit-x86 (i686, Debian i386) und 32-Bit-ARM (armv7, Debian armhf ab Debian 13 /
Raspberry Pi OS trixie): `.deb` und `.tar.gz`) stehen auf der
[Release-Seite](https://github.com/udvlp/Paxon-NT/releases). Unter macOS installiert Homebrew
es aus dem Tap `udvlp/tap`: `brew install --cask udvlp/tap/paxon`.

---

## Funktionen

**Verbindungen**

* Mehrere gleichzeitige Kanäle mit Kanalumschaltung, Monitor und Statuszeile
* Stationsdatenbank mit Rufzeichen, Notizen, Passwörtern (User/Sysop) und automatischer
  Passwortantwort; das Passwortfenster öffnet sich nach dem Login und nach eigenen Befehlen wie
  `SYS`, `SYSOP`, `PRIV` oder `PW`
* Gehörte Stationen: Ist der Monitor der aktive Kanal (F12), listet der Bereich darunter sie mit
  Uhrzeit, Funkkanal, Weg (direkt oder über welche Digipeater), Zahl der Frames und beim
  Soundmodem Pegel und Güte des letzten; ein Doppelklick öffnet den Verbinden-Dialog. Andere
  Stationen bekommen die letzten zehn mit `//mheard`
* Der Monitor nennt andere Protokolle beim Namen (NET/ROM, FlexNet, IP, ...) und zeigt lesbar,
  was NET/ROM- und FlexNet-Knoten einander melden; Datei › Monitor aufzeichnen schreibt die
  Frames aller Funkkanäle in eine Datei für Wireshark (pcapng). Ein Filter (Einstellungen ›
  Monitor) zeigt nur die Frames bestimmter Rufzeichen (`DB0ABC DG1FAZ-7 DB0*`) oder eines
  Funkkanals
* Der Monitor zeigt APRS-Frames als eine lesbare Zeile: Positionen mit den Nachkommastellen aus
  `!DAO!`, Kurs, Höhe, Leistung, Antenne und Reichweite (PHG, RNG), Status und Gerät von
  Mic-E-Stationen, rohe Sätze von GPS-Empfängern, Objekte, Nachrichten, Wetter und Telemetrie
  (die Werte wie gesendet)
* Ansicht › Verbindung mitlesen (auch im Kontextmenü des Monitors) zeigt eine Verbindung
  anderer als Gespräch: den Text beider Stationen in der richtigen Reihenfolge, wiederholte
  Frames nur einmal, fehlende gekennzeichnet; es beginnt mit dem, was vor dem Öffnen des
  Fensters gehört wurde
* Verbindung › Bake sendet einen Text als UI-Paket, auch über Digipeater, einmal oder alle 1 bis
  1440 Minuten, auf Wunsch mit Uhrzeit, Version oder der ersten Zeile einer Datei darin. Als
  APRS-Position nimmt sie einen Locator oder Koordinaten, ein Symbol und einen Kommentar und
  zeigt, was gesendet wird. Solange Baken wiederholt werden, ist rechts in der Menüzeile ihr
  Zeichen zu sehen, und Verbindung › Bake öffnet ihre Liste, in der sie ein- und ausgeschaltet
  und geändert werden. Nach einem Neustart des Cores laufen nur die weiter, für die du es
  gewählt hast
* Andere Programme (neu), etwa für APRS, arbeiten über die Geräte von Paxon, auf demselben Rechner
  oder im lokalen Netz: ein KISS-Server über TCP und ein AGWPE-Server, jeder im Core-Umschalter
  unter „Von anderen Rechnern erreichbar“ eingeschaltet, mit seinem Port und den Funkkanälen, die
  er anbietet. Ihre Frames stehen im Monitor wie die von Paxon selbst. Über den AGWPE-Server bauen
  Programme auch Verbindungen auf und werden gerufen, unter eigenen Rufzeichen, und lesen den
  Monitor mit. Ein Passwort kennt keines der beiden Protokolle; die Server lassen sich auf einzelne
  Adressen im Netz beschränken. Über Hostmode-TNCs und FlexNet gehen Verbindungen und UI-Frames mit
  Text, andere Frames eines Programms gehen dort nicht hinaus
* Eine eigene Begrüßung für die Zeit, in der kein Fenster (und kein Paxon Remote) mit dem Core
  verbunden ist: Einstellungen › Texte, „Begrüßung (abwesend)“, auch je Station. Bleibt sie leer,
  geht die normale Begrüßung hinaus
* Kompression des Textes einer Verbindung wie bei TNT und LinPac: `//COMP ON` bittet die
  Gegenstation, ab dann jedes Paket zu packen, `//COMP OFF` beendet es; bei Text ist etwa ein
  Drittel weniger zu senden
* Fernsteuerbefehle: die eigene Station über die Funkverbindung steuern; `//del` erst nach einem
  Sysop-Login mit `//sys` (MD5 über eine Zufallszahl und das Sysop-Passwort aus der
  Stationsdatenbank). `//time` antwortet mit Datum und Uhrzeit, `//uptime` damit, wie lange
  Paxon läuft, `//activity` damit, wie lange deine letzte Eingabe her ist (aus, bis du es
  erlaubst)
* Mehrere eigene Rufzeichen mit SSIDs; ein Connect nimmt zuerst eine SSID, die keine andere
  Verbindung benutzt
* Umlaute in Latin-1 (Windows-1252) und UTF-8: empfangener Text wird Zeichen für Zeichen
  gelesen, als UTF-8, wo die Bytes ein UTF-8-Zeichen bilden, sonst als Windows-1252.
  Verbindung › Zeichensatz legt fest, was eine Verbindung sendet: Latin-1 (Windows-1252, die
  Vorgabe), UTF-8 oder Automatisch (UTF-8, sobald die Gegenstation UTF-8 geschrieben hat);
  empfangener Text wird in jedem Fall erkannt

**Dateiübertragung**

* Senden: AutoBIN, DIDADIT, YAPP, 7Plus, GoText, Text. Der Senden-Dialog sagt, wie lange die
  Dateien brauchen: nach der Rate der letzten Übertragung auf der Verbindung, sonst nach der des
  Funkkanals, wo Paxon sie kennt (Soundmodem, AATiS-Modems)
* Bilder lassen sich vor dem Senden verkleinern, mit Vorschau, Größe und Sendezeit; auch ein Bild
  aus der Zwischenablage lässt sich senden. Das Original bleibt, wie es ist. Dateien gehen auf
  Wunsch als ZIP, wo sie dadurch kleiner werden
* Empfangen: AutoBIN, DIDADIT, YAPP, 7Plus, GoText; empfangene Dateien landen im
  Download-Ordner, bei einem Dienst ohne einen solchen in `received` in seinem Datenordner
* YAPP mit Prüfsummen (YappC) und Fortsetzen, für Mailboxen und Programme ohne DIDADIT: eine
  abgebrochene Datei geht dort weiter, wo sie aufgehört hat, wenn die Gegenstation das kann
* 7Plus wird dekodiert, sobald alle Teile da sind; Zeilen mit einem falschen Zeichen werden
  repariert, die Teile danach gelöscht; für fehlende oder beschädigte Zeilen entsteht eine
  `.err`-Datei für den Absender, und seine Korrekturdatei (`.cor`) vervollständigt die Datei,
  sobald sie empfangen ist, wie bei 7PLUS 2.25 (`decode_7plus` und `delete_7plus_parts` in
  `[files]` der `paxon.toml`)
* Kommt zu einer mit 7Plus gesendeten Datei eine `.err`-Datei zurück, schreibt Paxon die
  Korrekturdatei und fragt, ob es sie senden soll. Es findet die Datei dort, von wo sie gesendet
  wurde; für eine seitdem geänderte gibt es keine
* Sendewarteschlange, Vorlagen, Aufteilen großer Dateien (BinSplit), Vor- und Nachbearbeitung,
  CRC- und MD5-Prüfung
* Dateien per Drag-and-drop auf die Konsole, einen Kanalknopf oder den Sendedialog senden

**PGP**

* Klartextsignatur ausgehender Texte mit GnuPG (`gpg`); die Passphrase fragt GnuPG in seinem
  eigenen Pinentry-Fenster ab
* Prüfung eingehender signierter Nachrichten, optionaler Import empfangener Public-Key-Blöcke
  (standardmäßig aus) in einen eigenen Schlüsselbund von Paxon NT (`Station Keys` neben den
  Einstellungen), nicht in den persönlichen; Blöcke mit geheimen Schlüsseln werden abgelehnt

**Anbindung von TNC oder Modem**

* **FlexNet** über `flxapi32.dll` (nur Windows, über das 32-Bit-Hilfsprogramm `paxon-flexnet.exe`)
* **Hostmode** über eine serielle Schnittstelle: TNCs mit TheFirmware (TF) und andere
  WA8DED-kompatible TNCs; unter macOS und Linux wird der Port über seinen Namen gewählt
  (USB-Adapter)
* **AXUDP**: AX.25 über UDP zu einem Knoten oder einer anderen Station, ohne TNC. Paxon NT
  übernimmt AX.25-Layer 2 selbst, mit Umfang und Timing von TheFirmware 2.7b, dazu AX.25 2.2
  (Modulo 128, XID, empfangene SREJ): 2.2 wird von Stationen angenommen, die es anbieten; eigene
  Verbindungen nutzen SABM. Die Zeile `@V 2` in den Parametern des Ports lässt ihn zuerst SABME
  versuchen, mit Rückfall auf SABM, `@V 0` hält ihn bei 2.0. Wie in Paxon werden Datagramme nur
  von der IP-Adresse der Gegenstation angenommen (beliebiger Quellport), ohne weitere
  Authentifizierung. Datagramme von AXUDP Version 2, deren Kopf Pegel und Güte eines Frames an
  einem entfernten Empfänger nennt, werden ebenfalls gelesen; die Liste der gehörten Stationen
  zeigt sie. Geräte mit demselben lokalen UDP-Port teilen ihn sich, sodass du mit einem
  Knoten viele Partner auf einem Port haben kannst.
* **AXIP**: AX.25 direkt in IP-Paketen (Protokoll 93, RFC 1226), ohne UDP, für Knoten, die es
  noch sprechen. Layer 2 läuft wie bei AXUDP. Ports gibt es nicht: Ein Gerät wird an der
  Adresse seiner Gegenstation (IPv4) erkannt, jede Station kann also nur ein Gerät haben, und
  Router mit NAT lassen das Protokoll meist nicht durch. Es braucht Rechte, die Paxon NT von
  sich aus nicht hat, siehe [Voraussetzungen zur Laufzeit](#voraussetzungen-zur-laufzeit); wo
  beides geht, ist AXUDP die einfachere Wahl.
* **KISS** und **6PACK** über eine serielle Schnittstelle: TNCs, die nur HDLC machen und den
  Sender tasten. Layer 2 läuft wie bei AXUDP; bei 6PACK übernimmt Paxon NT zusätzlich den
  Kanalzugriff (p-Persistenz mit dem DCD des TNC). 6PACK arbeitet wie der FlexNet-Treiber
  `6pack.dll`: Ein Gerät bedient einen TNC eines Rings von bis zu sieben an der Schnittstelle
  (seine Nummer steht, wo KISS seinen Port hat), und „Kalibrieren“ auf der Geräteseite
  kalibriert ihn eine Minute lang oder bis „Stoppen“. Für mehrere TNCs eines Rings, etwa die
  beiden Modems eines TNC3S, oder mehrere Ports eines Mehrport-KISS-TNC legt man je ein Gerät
  an derselben seriellen Schnittstelle mit eigener Nummer an; sie teilen sich die Schnittstelle
  (mit Baudrate und Handshake des Geräts, das sie zuerst geöffnet hat) und sind beim Connect je
  ein eigener Port. Kennt ein KISS-TNC eine Prüfsumme auf der seriellen Leitung (SMACK oder die
  von RMNC und FlexNet), lässt sie sich einschalten: Ein auf der Leitung beschädigter Rahmen
  wird dann verworfen und wiederholt. Die Seite „KISS-Modus“ seiner Einstellungen schaltet
  einen TNC mit Zeilen für seinen Befehlsmodus in KISS, auch wenn er dorthin zurückfällt, und
  beim Schließen des Geräts wieder heraus; Vorlagen tragen die Zeilen für einen TNC2 (TAPR oder
  TheFirmware) und die TNCs in Kenwood TH-D72, TM-D710, TH-D74 und TH-D75 mit Datenband und
  1200 oder 9600 Bit/s ein (mit den Funkgeräten bisher ungetestet)
* **SRP** (neu: noch mit keinem echten TNC erprobt), das Serial Ring Protocol von DL1GJI,
  dessen Master bei (X)NET SRPM heißt: mehrere TNCs im Ring an einer seriellen Schnittstelle,
  bis zu 16 Funkports, jeder Rahmen mit Prüfsumme. Es läuft auf einem TNC2 und einem TNC3 mit
  der Software TRKISS. Die TNCs nummerieren ihre Ports selbst, in der Reihenfolge, in der sie
  im Ring aufeinander folgen; für jeden Port legt man ein Gerät mit seiner Nummer (ab 0) an,
  alle an derselben seriellen Schnittstelle. Layer 2 läuft in Paxon NT, den Kanalzugriff machen
  die TNCs. Der Status nennt die Version des TNC und die Baudrate seines Modems, sobald der TNC
  sie meldet, und sagt, wenn der Ring nicht antwortet oder den Port nicht hat; „Kalibrieren“
  auf der Geräteseite kalibriert. Ein TNC, der erst eingeschaltet werden muss, etwa SCS
  PTC-IIpro und DR-7800 (Befehl `@K`), bekommt Zeilen für seinen Befehlsmodus, solange der Ring
  nicht antwortet: Seite „KISS-Modus“ der Einstellungen wie bei KISS, bei einem Port des Rings;
  ob KISS am Ende verlassen wird, bestimmt das Gerät, das zuletzt schließt. Ein Core auf einem
  anderen Rechner braucht ebenfalls eine Version, die das Gerät kennt, und ein älteres Fenster
  zeigt es nicht.
* **IPKISS** (neu: noch mit keinem echten TNC erprobt): ein TNC4e von DL1GJI im Netzwerk, der für
  jeden seiner Funkports eine eigene IP-Adresse hat; für jeden Port legt man ein Gerät mit seiner
  Adresse an. Die Rahmen gehen als AXUDP (UDP-Port 93) oder AXIP, je nachdem, wie `ipkiss` auf dem
  TNC gestartet ist; dort muss dieser Rechner als Ziel stehen. Layer 2 läuft in Paxon NT, den
  Kanalzugriff macht der TNC und bekommt dafür TXDELAY, Persistenz, Slottime, TXTAIL und Duplex, jede
  Minute und nach einem Reset erneut. Der Status nennt seine Version und die Baudrate seines Modems,
  sobald der TNC sie meldet. Dass ein TNC nicht antwortet, kann er nicht sagen, denn ein TNC darf
  schweigen. Für einen TNC ohne Prüfsummen (`ipkiss -c`) schaltest du deren Auswertung aus. Ein Core
  auf einem anderen Rechner braucht ebenfalls eine Version, die das Gerät kennt, und ein älteres
  Fenster zeigt es nicht.
* **AATiS-Modems** AS296 und AS607 am USB (9600 und 4800 Baud FSK, 1200 Baud AFSK und die
  beiden Satellitenbetriebsarten 9600/1200 und 1200/9600), ohne Treiber: Paxon NT spricht sie
  als USB-HID-Geräte an, stellt Betriebsart und TXDELAY ein und übernimmt Layer 2 und den
  Kanalzugriff (p-Persistenz mit dem DCD des Modems) selbst; die Rahmen tragen die
  FlexNet-Prüfsumme, wie sie der Linux-Treiber von DG1CPA sendet. Linux braucht für
  `/dev/hidraw*` die udev-Regel `packaging/linux/70-paxon-aatis.rules`; die .deb-, .rpm- und
  Arch-Pakete installieren sie, das tar.gz enthält sie (nach `/etc/udev/rules.d` kopieren und
  das Modem neu einstecken).
* **PR430** über eine serielle Schnittstelle: der 70-cm-Transceiver mit seinem 6PACK-Modem, so
  angesteuert wie vom FlexNet-Treiber `pr430.dll`. Paxon NT stellt Frequenz, Ablage,
  Betriebsart (9600 Baud FSK, 1200 Baud AFSK) und Sendeleistung aus den Geräteeinstellungen ein
  und zeigt Frequenz und Betriebsart des Transceivers im Status; „Kalibrieren“ auf der
  Geräteseite kalibriert ihn. Das Quansheng UV-K5 V3 mit seiner 6PACK-Firmware wird genauso
  angesteuert, auch auf 2 m.
* **Direwolf**, das Soundkarten-Modem in Software, über TCP mit KISS: Rechner und KISS-TCP-Port
  (vorgegeben `localhost:8001`), der KISS-Port ist Direwolfs Funkkanal. Layer 2 läuft in Paxon
  NT wie bei KISS; Direwolf tastet den Sender und übernimmt den Kanalzugriff mit den Zeiten
  seiner Konfigurationsdatei, sofern „Parameter an TNC senden“ nicht gesetzt ist. Der Status
  zeigt Direwolfs Version (ab 1.7); solange Direwolf nicht läuft, versucht Paxon NT alle 5
  Sekunden, sich zu verbinden. Auf Wunsch startet Paxon NT Direwolf auf diesem Rechner, wenn er
  nicht läuft (das Programm, vorgegeben `direwolf` aus dem PATH, und seine Konfigurationsdatei,
  übergeben mit `-c`), höchstens einmal je Minute, unter Windows in einem eigenen
  Konsolenfenster; Direwolf läuft weiter, wenn Paxon NT endet. Andere Programme, die KISS über
  TCP anbieten, gehen genauso.
* **AGWPE** (neu: noch nicht an einem echten Server ausprobiert): die AGW Packet Engine oder
  ein anderes Programm mit ihrer TCP-Schnittstelle: Rechner und TCP-Port (vorgegeben
  `localhost:8000`), der Funkport des Servers nach dessen Zählung (ab 1) sowie Benutzer und
  Passwort für einen Server, der eine Anmeldung verlangt (die Schnittstelle überträgt sie
  unverschlüsselt). Darüber gehen nur rohe Rahmen: Layer 2 läuft in Paxon NT wie bei KISS,
  nicht im Server; der tastet den Sender und übernimmt den Kanalzugriff mit seinen eigenen
  Zeiten. Solange der Server nicht läuft oder nicht antwortet, versucht Paxon NT alle 5
  Sekunden, sich zu verbinden; der Status nennt den Grund. Ein Core auf einem anderen Rechner
  braucht ebenfalls eine Version, die das Gerät kennt, und ein älteres Fenster zeigt es nicht.
* **PaxNet** (neu), ein Knoten (Digipeater) im Core,
  eingerichtet mit Extras › PaxNet, mit eigenem Rufzeichen. Stationen verbinden sich mit ihm oder durch ihn
  hindurch, auch von einem Funkkanal auf einen anderen (AXUDP, AXIP, KISS, 6PACK, SRP, IPKISS, AGWPE, Direwolf,
  Soundmodem und ähnliche, nicht Hostmode und FlexNet); an seinem Prompt verbinden sie sich
  weiter und fragen nach gehörten Stationen, den Benutzern und deinen Texten. Baken unter
  seinem Rufzeichen (Verbindung › Bake) und eine Sperrliste gehören dazu. Mit anderen Knoten spricht er FlexNet (Linkzeiten, Ziele, Wegsuche,
  Kopfkompression) und NET/ROM (NODES-Rundsprüche, INP3), sodass Stationen ferne Ziele allein mit
  deren Rufzeichen erreichen; auf Funk läuft er mit Links zu FlexNet und (X)NET, über AXUDP
  ausprobiert ist er mit (X)NET 1.39, LinBPQ und FlexNet32. Auf einem Port kann er DAMA-Master sein, Ports an einem Sender wechseln sich ab,
  und ein Sysop kann sich von außen anmelden, mit einem Passwort, das nie über Funk geht. Eine
  seiner SSIDs kann eine Station auf einem Port sein, etwa eine Mailbox (Nachbar `2 DB0XYZ-8 LOCAL`):
  Andere kennen nur den Knoten, ein Connect auf DB0XYZ-8 erreicht von überall die Mailbox und, solange
  sie nicht antwortet, den Knoten selbst. PaxNet hat einen Convers, eine Konferenz in Kanälen mit dem
  Protokoll von ppconvers: `CONVERS [Kanal]` am Prompt führt hinein, `/help` nennt seine Befehle,
  und Partner aus den Einstellungen (über Funk oder über TCP im Internet, jeder trägt den
  anderen ein) verbinden ihn mit denen anderer Knoten; ausprobiert mit conversd-saupp 1.70a und
  (X)NET 1.39. Ein Sysop kann sie auch im Convers selbst eintragen (`/links DB0XYZ`,
  `/links - DB0XYZ`). Am
  Prompt sieht der Sysop alle Einstellungen von PaxNet außer dem Passwort und ändert sie über Funk,
  mit den Befehlen von FlexNet (`MY`, `L`, `P`, `MODE`, `WRITE`; `H` zählt sie auf): Was den Sysop
  aussperren könnte, springt nach 10 Minuten zurück, wenn es nicht über eine neue Verbindung mit
  `OK` behalten wird. Nach der Anmeldung gilt wie bei FlexNet alles auf dieser Verbindung als vom
  Sysop: Wer unter demselben Rufzeichen sendet, könnte Befehle einschleusen. Jeder Port hat eine
  frei wählbare Nummer, für PaxNet und den Monitor dieselbe, und ein Kanal kann nur
  für PaxNet da sein, nicht für Paxon. PaxNet ist aus, bis du es dort einschaltest; solange es
  läuft, läuft Paxon auch ohne Fenster weiter. Ein kurzer Neustart, etwa für ein Update, beendet
  seine Verbindungen nicht: Besucher, Nachbarn und der Convers machen danach weiter (Partner über
  TCP werden neu gerufen). Du selbst besuchst ihn über den Kanal „PaxNet“ im
  Connect-Dialog; Ansicht › PaxNet-Status zeigt seine
  Nachbarn, Ziele und Verbindungen. Einer je Core; ein Core auf einem anderen Rechner
  braucht ebenfalls eine Version, die ihn kennt. Auf einem Raspberry Pi oder einem Server ohne Desktop
  genügt der Core: [PAXNET.de.md](PAXNET.de.md) führt vom Paket bis zum laufenden Knoten.
* **Soundmodem** (neu): die Soundkarte als Modem,
  ohne weiteres Programm, auf jedem System: 300 Baud AFSK (1600/1800 Hz), 1200 Baud AFSK
  (1200/2200 Hz) und 9600 Baud FSK nach G3RUH (braucht eine Soundkarte mit mindestens
  38400 Hz und ein Funkgerät mit 9600-Baud-Anschluss). Aufnahme- und Wiedergabegerät
  (Standard: das des Systems), Sendepegel und die PTT: keine (VOX), RTS oder DTR einer
  seriellen Schnittstelle, ein GPIO-Pin eines USB-Soundchips der CM108-Familie (die
  meisten Soundkarten-Interfaces; Linux braucht Lese- und Schreibrecht auf sein
  `/dev/hidraw*`) oder CI-V, die Befehlsschnittstelle der Icom-Transceiver (ein IC-705
  braucht dann nur sein USB-Kabel; Adresse und Baudrate wie im Transceiver eingestellt, noch
  nicht an einem echten Gerät erprobt). Mehrere Soundmodems können eine Soundkarte benutzen:
  zwei Funkgeräte an ihrem linken und rechten Kanal, jedes mit eigener PTT (etwa RTS und DTR
  einer seriellen Schnittstelle), oder 1200 und 9600 Baud gleichzeitig an einem Funkgerät. Dafür
  bei beiden dieselben Geräte, Kanäle und dieselbe PTT wählen; sie warten dann aufeinander, und
  während eines sendet, sendet und hört das andere nicht. Der Demodulator dekodiert mit mehreren Entscheidern zugleich und kommt so
  mit der Schieflage des NF-Pegels zwischen Funkgeräten zurecht; Layer 2 und der Kanalzugriff
  (p-Persistenz mit dem DCD des Demodulators) laufen in Paxon NT wie bei den AATiS-Modems.
  Vorwärtsfehlerkorrektur: Frames gehen als reines AX.25, als FX.25 (Reed-Solomon-Prüfbytes,
  die AX.25-Empfänger überspringen) oder als IL2P (mit oder ohne dessen CRC; nur
  IL2P-Stationen lesen es); empfangen werden alle drei zugleich verstanden. Die Seite
  „Empfang“ seiner Einstellungen zeigt bei laufendem Gerät den Aufnahmepegel (zu leise, gut,
  übersteuert), ob der Kanal belegt ist, die empfangenen, korrigierten und beschädigten Frames
  sowie Pegel und Güte des letzten; die Geräteliste zeigt sie in Kurzform. Um den
  Hub des Senders einzustellen, sendet „Kalibrieren“ auf der Geräteseite eine Minute lang oder
  bis „Stoppen“ ein Testsignal: Mark-, Space- oder Wechselton, bei 9600 Baud einen
  Bitfehlertest, dessen Fehler die Seite „Empfang“ einer anderen Station mit Paxon NT zählt.
  Baken und andere UI-Frames, die eine Minute auf einen freien Kanal gewartet haben, werden nicht mehr gesendet. Für Paxon NT nach
  den veröffentlichten Beschreibungen und Spezifikationen geschrieben (MIT); kein Code von
  Dire Wolf oder seinen Portierungen.

**Benutzeroberfläche**

* Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch
* Einstellbare Klänge, Farben und Schriften; Terminalschrift enthalten
* Benachrichtigungen des Systems (neu), solange Paxon nicht vorn ist: eine Station verbindet sich
  oder klingelt; auf Wunsch auch empfangener Text, Trennungen und Dateiübertragungen, jeweils
  neben dem Klang unter Einstellungen › Klänge eingeschaltet. Ein Klick holt den Kanal nach vorn.
  (Linux: der Benachrichtigungsdienst der Oberfläche; macOS fragt einmal, ob Paxon sie zeigen
  darf.)
* Der Fensterrahmen des Systems; am rechten Ende der Menüzeile der Core-Umschalter (der Core,
  mit dem das Fenster arbeitet, mit Namen: der dieses Rechners oder einer auf einem anderen,
  verbunden oder verloren; ein Klick öffnet die Liste der Cores) und das Symbol der Geräte
  (alle bereit oder nicht; ein Klick öffnet Einstellungen › Geräte)
* Neue Versionen: angeboten, sobald sie erscheinen, und mit einem Klick installiert (siehe unten)

## Neue Versionen und Datenschutz

Paxon NT sendet nichts irgendwohin außer über deine Funk-Anschlüsse, mit einer Ausnahme, über
die du entscheidest: der Suche nach neuen Versionen.

* **Wann:** Beim ersten Start fragt Paxon NT, ob es nach neuen Versionen suchen darf. Nur wenn
  du zustimmst, fragt es bei GitHub nach, bei jedem Start und dann stündlich. Deine Antwort
  kannst du unter Einstellungen › Erweitert ändern. Info › Nach Updates suchen fragt einmal,
  wann immer du es anklickst.
* **Was gesendet wird:** eine Anfrage an `api.github.com` nach dem neuesten Release von
  Paxon NT. Wie jede Verbindung zeigt sie GitHub deine IP-Adresse und die Uhrzeit; die Anfrage
  nennt nur Paxon NT und seine Version (`User-Agent: Paxon-NT/<Version>`). Paxon NT merkt sich
  die neueste angebotene Version in `client.state.toml`, damit es jede Version nur einmal
  anbietet.
* **Installieren:** Eine neue Version wird nur geladen, wenn du zustimmst. Mit dem
  Windows-Installer, als macOS-App oder als AppImage installiert, lädt Paxon NT das Paket des
  Releases und `SHA256SUMS.txt` aus diesem GitHub-Release, installiert das Paket nur, wenn seine
  Prüfsumme stimmt (unter Windows außerdem nur, wenn Windows der Signatur des Installers traut
  und sie vom Herausgeber des installierten Programms stammt), beendet sich und startet die neue
  Version (unter Windows, nachdem Windows nach Administratorrechten gefragt hat). Ein AppImage
  mit dem Namen aus dem Release (`Paxon-<Version>-x86_64.AppImage`) wird durch das neue unter
  dessen Namen ersetzt; ein von dir umbenanntes behält deinen Namen. Das Update ersetzt Fenster
  und Core zusammen.
* **Linux-Pakete (.deb, .rpm, Arch):** Nach deinem Ja fragt das System nach dem Passwort
  (`pkexec`), und das installierte Core-Programm lädt als root die Pakete `paxon-core` und
  `paxon` aus diesem Release, prüft sie gegen `SHA256SUMS.txt` und installiert sie mit der
  Paketverwaltung des Systems; das Fenster übergibt ihm nur die Version. Danach fragt Paxon NT,
  bevor es sich beendet und die neue Version startet. Ein Core, der als Dienst des Systems oder
  des Benutzers läuft, wird neu gestartet; ein Core des Fensters wird durch den neuen ersetzt,
  seine Verbindungen bleiben erhalten wie bei jedem Beenden. Wo das System nicht nach dem
  Passwort fragen kann (kein `pkexec`, kein polkit-Agent in der Sitzung), bietet Paxon NT die
  Seite des Releases an.
* **Andere Pakete (zip, tar.gz)** werden aktualisiert, wie sie installiert wurden; dort öffnet
  Paxon NT die Seite des Releases.

---

## Voraussetzungen zur Laufzeit

* Windows 10/11 (x64), Windows 7 SP1 oder neuer (32-Bit-Version), macOS oder Linux mit X11
  oder Wayland
* Linux: ALSA für Klang; Dateidialoge über xdg-desktop-portal oder zenity; `pkexec` (polkit), um
  neue Versionen der .deb-, .rpm- und Arch-Pakete aus dem Fenster zu installieren
* Je nach eingestelltem Gerät: FlexNet (`flxapi32.dll`, Windows), ein serieller TNC im
  Hostmode, KISS, 6PACK oder SRP, ein AATiS-USB-Modem, ein PR430, Direwolf, ein
  AGWPE-Server, eine AXUDP- oder AXIP-Gegenstation, ein TNC4e mit IPKISS oder eine Soundkarte mit
  Funkgeräte-Interface
* Für AXIP (und IPKISS darüber) das Recht, Raw-Sockets zu öffnen. Ohne dieses Recht sagt das
  Gerät es in seinem Status, und alles andere läuft weiter:
  * Windows: Administratorrechte, Paxon NT also mit „Als Administrator ausführen“ starten (der
    Dienst läuft als LocalService und kann AXIP nicht nutzen). Die Firewall muss die Pakete
    hereinlassen, zum Beispiel mit
    `netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=<Gegenstation>`.
  * Linux: die Capability `CAP_NET_RAW`. Der Systemdienst bekommt sie mit
    `sudo systemctl edit paxon-core.service` und den Zeilen `[Service]`,
    `CapabilityBoundingSet=CAP_NET_RAW` und `AmbientCapabilities=CAP_NET_RAW`, danach
    `sudo systemctl restart paxon-core.service`. Für einen Core, der als Benutzer läuft:
    `sudo setcap cap_net_raw+ep /usr/bin/paxon-core` (gilt für alle Benutzer des Rechners und
    ist nach jedem Update zu wiederholen).
  * macOS: nur root-Rechte, die weder die App noch ihre Dienste haben.
* Für einen lokalen UDP-Port unter 1024 unter Linux, etwa Port 93 von IPKISS über AXUDP, die
  Capability `CAP_NET_BIND_SERVICE`, vergeben wie `CAP_NET_RAW` oben.
* Für PGP: GnuPG 2 (unter Windows z. B. aus [Gpg4win](https://www.gpg4win.org/)). Paxon NT
  sucht `gpg` in `Program Files\GnuPG\bin` und im Suchpfad.

FlexNet und GnuPG sind eigenständige Programme ihrer jeweiligen Autoren. Sie sind nicht Teil
dieses Repositorys.

**Einstellungen** werden in einer Datei `paxon.toml` im Konfigurationsordner des Benutzers
gespeichert (`%APPDATA%\Paxon`, `~/Library/Application Support/Paxon`, `~/.config/paxon`), nicht
in der Registry. Beim ersten Start unter Windows übernimmt Paxon NT die Einstellungen einer
installierten Delphi-Version aus `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon`.
`paxon.toml` enthält die Einstellungen des Cores (Rufzeichen, Geräte, Kanäle, Texte, Ordner);
die des Fensters (Darstellung, Klänge, Benachrichtigungen, Startbild, Update-Prüfung) stehen
daneben in `client.toml`. Was das Programm während des Laufs für sich festhält, steht in
`state.toml` (die über einen Neustart gehaltenen Verbindungen; die von PaxNet stehen vom Ende
bis zum nächsten Start in `paxon-paxnet.state`) und `client.state.toml`
(Fensterpositionen, die Listen der zuletzt benutzten Einträge). Das erste Speichern einer `paxon.toml` einer früheren
Version verschiebt die Werte des Fensters in die neuen Dateien und behält die alte Datei als
`paxon.toml.bak`. Eine andere Einstellungsdatei (`--config test.toml`) hat ihre eigene
`test.state.toml`, `test.client.toml` und `test.client.state.toml`. Kommandozeile:

```
paxon [--config <paxon.toml>] [--lang DE|EN|FR|ES|IT|PT|NL] [--import-registry | --import-reg <file.reg>]
paxon --version
```

`--import-registry` importiert die Delphi-Einstellungen erneut, `--import-reg` aus einem
`.reg`-Export (etwa um sie von Windows auf ein anderes System mitzunehmen); die alte Datei bleibt
als `paxon.toml.bak` erhalten.

Paxon NT wird neben der Delphi-Version installiert: Beide können gleichzeitig installiert sein.

Als AppImage gestartet, legt Paxon NT für den Benutzer seinen Menüeintrag und sein Symbol an
(`~/.local/share/applications/paxon.desktop`, `~/.local/share/icons/hicolor`), damit Desktops
wie GNOME sein Symbol zeigen; wird das AppImage verschoben, zieht der Eintrag mit. Es schreibt
nichts, wo ein Paket Paxon installiert hat oder schon eine eigene `paxon.desktop` des Benutzers
liegt.

Das Fenster wird in der Skalierung des Bildschirms gezeichnet (Windows, macOS, Wayland). X11
kennt keine: Dort nimmt Paxon NT wie GTK- und Qt-Programme die Schriftauflösung `Xft.dpi`, die
der Desktop setzt (120 sind 125 %, 192 sind 200 %), und ohne sie 100 %.
`WINIT_X11_SCALE_FACTOR` setzt den Faktor direkt (`2`), `randr` nimmt ihn aus der Größe des
Monitors. Das Protokoll `paxon.log` nennt die Skalierung und woher sie kommt.

### Sicherung, Umzug, Diagnose

Datei › Sicherung legt die Einstellungen, die Stationsdatenbank, eigene Klänge, die
PGP-Schlüssel der Stationen und auf Wunsch die Texte der Kanäle in eine ZIP-Datei. Passwörter
und Schlüssel kommen nur mit einem eigenen Passwort verschlüsselt hinein (AES-256-GCM, der
Schlüssel mit PBKDF2 aus dem Passwort), sonst bleiben sie weg. Einspielen zeigt zuerst, was die
Sicherung enthält, und fragt, was davon übernommen wird. Danach beendet sich Paxon, startet neu
und setzt es ein; der Stand davor bleibt mit seinen Passwörtern im Ordner `Backups` neben den
Einstellungen und lässt sich genauso wieder einspielen. Die Zugangsschlüssel anderer Rechner und
der Schlüssel für das Relay sind eine eigene Auswahl: Übernimm sie nur, wenn der Rechner den
alten ersetzt, denn zwei Cores mit demselben Schlüssel stören sich am Relay.

Das Diagnosepaket enthält die Protokolle, die Versionen, Namen und Größen der Dateien von Paxon
und die Einstellungen ohne Passwörter und Schlüssel; Rufzeichen und Adressen stehen darin.

Ohne Fenster und für einen Dienst (seine Einstellungsdatei mit `--config`, für `--restore` der
Core beendet; das Passwort wird von der Konsole gelesen):

```
paxon-core [--config <paxon.toml>] --backup <datei.zip> [--with-texts] [--with-keys]
paxon-core [--config <paxon.toml>] --restore <datei.zip> [--with-keys]
paxon-core [--config <paxon.toml>] --diagnosis <datei.zip>
```

### Fenster und Core

Jedes Paket enthält zwei Programme: das Fenster `paxon` und den Core `paxon-core` (Anschlüsse,
Verbindungen, Übertragungen; ohne Fenster). Das Fenster startet den Core daneben und spricht mit
ihm über einen WebSocket auf diesem Rechner; ohne `paxon-core` läuft es nicht. Der Core kann auch allein
als Dienst laufen, sodass die Verbindungen ohne Fenster weiterlaufen und sich Fenster auf
anderen Rechnern mit ihm verbinden (Core-Umschalter › Von anderen Rechnern erreichbar):

```
paxon-core --install-service [--system|--user] [--config <paxon.toml>] [--listen <Adresse>]
paxon-core --uninstall-service | --service-status [--system|--user]
paxon-core --check [--system|--config <paxon.toml>]
paxon-core --status [--json] | --node <Rufzeichen> [--system|--config <paxon.toml>]
paxon-core --list-devices
paxon-core --setup-paxnet | --edit [--user|--config <paxon.toml>]
sudo paxon-core --install-update <Version>|latest
```

`--status` zeigt, wie es dem laufenden Core geht: seine Ports und PaxNet mit Nachbarn, Zielen und
Verbundenen (`--json` für Programme; Exit-Code 1, wenn etwas nicht geht, 2, wenn kein Core läuft).
`--node` öffnet den Prompt von PaxNet im Terminal, verbunden als `<Rufzeichen>` und mit den Rechten
des Sysops. Beide nehmen den Core des Benutzers oder, wenn keiner läuft, den des Systemdienstes und
starten selbst keinen. `--list-devices` zeigt die seriellen Ports, AATiS-Modems und Soundkarten so,
wie die Einstellungen sie nennen.

`--setup-paxnet` richtet PaxNet samt Dienst mit Fragen im Terminal ein (deutsch oder englisch).
`--edit` öffnet eine Kopie der Einstellungen in einem Editor und übernimmt sie erst, wenn sie wie mit
`--check` geprüft ist. Beide meinen die Einstellungen des Systemdienstes (unter macOS die des
Benutzers), wenn `--user` oder `--config` keine anderen nennt, und starten den Dienst damit neu.
`--install-update` installiert ein Release über die Linux-Pakete; `latest` fragt GitHub nach dem
neuesten. Die Pakete enthalten eine man-Page, `man paxon-core`.

`--check` sieht die Einstellungen durch, ohne etwas zu starten oder zu ändern: vertippte
Schlüssel, Zeilen von PaxNet, die sich nicht lesen lassen, Ports, die es nicht gibt, dazu die
Ports mit Nummer und Name (Exit-Code 0 ohne Befund, sonst 1). `--system` meint dabei wie bei
`--add-client`, `--remove-client`, `--clients`, `--relay`, `--backup`, `--restore` und
`--diagnosis` die Einstellungen des Systemdienstes. `--help` listet alle Optionen auf. Das
Protokoll nennt die Ports, wie es ihnen geht, PaxNet mit seinen Nachbarn und was an den
Einstellungen nicht stimmt. Ein Dienst, dessen Einstellungsdatei sich nicht lesen lässt, endet und
lässt die Datei, wie sie ist (ein Core des Benutzers legt sie beiseite und startet mit den
Vorgaben).

* **Windows:** Das Setup bietet „Paxon Core als Dienst einrichten“ (still: `/SERVICE`): den
  Dienst `PaxonCore` unter LocalService mit seinen Daten in `%ProgramData%\Paxon NT` und eine
  eingehende Firewall-Regel „Paxon NT Core“ für `paxon-core.exe` in privaten und
  Domänennetzen. `--user` richtet stattdessen eine Aufgabe bei der Anmeldung ein.
* **Linux:** Die .deb-, .rpm- und Arch-Pakete gibt es zu zweit: `paxon-core` (der Core, seine
  systemd-Units für System und Benutzer, das Konto `paxon` mit `/var/lib/paxon`, die udev-Regel;
  er braucht nur glibc, libgcc und libasound und lässt sich so auf einem Raspberry Pi ohne
  Desktop installieren) und `paxon`, das `paxon-core` in genau seiner Version braucht
  (das .deb: in seiner oder einer neueren). Beide in einem Befehl installieren und
  aktualisieren. Die Pakete schalten den Dienst nie ein; ein Update startet einen laufenden
  neu, das Entfernen des Pakets hält ihn an. Das tar.gz enthält beide Programme; das
  AppImage startet den Core mit `--core`
  (`./Paxon-<version>-x86_64.AppImage --core --install-service --user`). Andere
  Init-Systeme starten `paxon-core --service --config <Datei>`;
  `packaging/linux/paxon-core.openrc` ist ein Beispiel für OpenRC.
* **macOS:** `Paxon.app/Contents/MacOS/paxon-core`; `--install-service` richtet ihn als
  LaunchAgent `app.paxon.core` des Benutzers ein.

Das Fenster macht dasselbe im Core-Umschalter unter „Von anderen Rechnern erreichbar“ ›
„Betrieb ohne Fenster“, eine Wahl aus vier: Paxon läuft nur, solange ein Fenster offen ist,
nach dem Fenster weiter bis zur Abmeldung, ab der Anmeldung des Benutzers (Dienst des
Benutzers) oder ab dem Rechnerstart (Dienst des Rechners: mit Administratorrechten, die das
System abfragt; der Dienst übernimmt die Daten der Einstellungen des Fensters mit
`--take-data <paxon.toml>`). Die Seite zeigt, wie Paxon gerade läuft und was die Wahl
bedeutet; OK oder Übernehmen richtet den gewählten Dienst ein und entfernt den bisherigen. Sein
eigener Core endet zuvor, und das Fenster wechselt zum Core des Dienstes.

Ein Fenster mit den Standardeinstellungen nimmt den laufenden Core des Systemdienstes, statt
einen eigenen zu starten, wo es den Schlüssel des Dienstes lesen darf: unter Windows der
Benutzer, der den Dienst eingerichtet hat, unter Linux und macOS die Mitglieder der Gruppe
`paxon` (`_paxon` unter macOS; wer ihn mit sudo einrichtet, wird aufgenommen). Ein Dienst
schreibt Start, Ende, Fehler und abgewiesene Verbindungen auch ins Protokoll des Systems: das
Windows-Anwendungsprotokoll (Quelle `PaxonCore`), das vereinheitlichte Protokoll von macOS,
unter Linux das Journal.

Ein Fenster auf einem anderen Rechner braucht einen Schlüssel des Cores. Auf dem Rechner des
Cores wählt „Von anderen Rechnern erreichbar“ im Core-Umschalter „Nur dieser Rechner“ oder „Im
lokalen Netz“ (alle Netze des Rechners, Port 7040; andere Adresse oder anderer Port unter „Mehr…“;
gilt sofort und zeigt die Adresse, unter der andere den Core erreichen) und lässt die anderen
Rechner einzeln zu: „Rechner zulassen…“ gibt den Schlüssel des neuen als Zugangszeile
`paxon://connect?...` und ihren QR-Code, zum Kopieren oder Scannen (ohne Fenster:
`paxon-core --add-client <Name> --qr`); die Liste zeigt, wann sich jeder zuletzt verbunden hat,
und „Sperren“ nimmt einem Rechner seinen Schlüssel (der Schlüsselname gilt in jeder
Schreibung). Auf dem anderen Rechner übernimmt „Anderen Rechner hinzufügen“ im Core-Umschalter
die Zugangszeile aus der Zwischenablage oder eingefügt (oder Adresse, Schlüsselname und
Schlüssel unter „Von Hand“) und einen Kurznamen (leer: der Name des anderen Rechners); OK prüft
zuerst die Verbindung: erreicht, kommt der Core in die Liste des Umschalters
(`<stem>-cores.toml`, geordnet, umbenannt und mit neuem Zugang über „Verwalten“), und das
Fenster wechselt sofort zu ihm, zurück zum lokalen über die Liste; nicht erreicht, sagt der
Dialog warum und kann ihn trotzdem aufnehmen.
Was in den Eingabezeilen vorgeschrieben ist, bleibt beim Core, für den es geschrieben wurde. Ein
Core hinter NAT ist über ein Relay erreichbar, wenn sein Benutzer das
einschaltet („Von anderen Rechnern erreichbar“, vorbelegt mit dem öffentlichen Relay `wss://relay.paxon.app`,
oder `paxon-core --relay <wss://...>`): zuerst wird die Adresse versucht, dann das Relay. Zu sendende Dateien gehen zuerst auf den Rechner des Cores; Datei ›
Dateien auf <Name> holt, was der Core empfangen hat, und die Ordner der Einstellungen werden auf
dem Rechner des Cores gewählt. Einem Core, der älter ist als das Fenster, wird ein Update auf
die Version des Fensters angeboten (auch in der Liste des Core-Umschalters): Der Core der
Linux-Pakete und der Windows-Dienst installieren es über einen Helfer mit
Administratorrechten (`paxon-core-update.path`, der Dienst `PaxonCoreUpdate`), der vom Core
nur die Version nimmt und das Release selbst lädt und prüft; ein AppImage oder die macOS-App
ersetzen sich selbst. Ohne Dienst aktualisiert ein Fenster auf dem Rechner des Cores sich und
seinen Core nach einem Hinweis; ohne Fenster dort startet der Core die neue Version selbst.

Ohne Fenster auf seinem Rechner wird ein Core in seiner Einstellungsdatei erreichbar gemacht:
`listen` in `[general]` der `paxon.toml` (`/var/lib/paxon/paxon.toml` beim Linux-Systemdienst,
`%ProgramData%\Paxon NT\paxon.toml` beim Windows-Dienst, `/Library/Application
Support/Paxon NT/paxon.toml` bei dem von macOS, sonst die oben genannte Datei des Benutzers).
Das ist Adresse und Port, unter denen andere den Core erreichen: `"0.0.0.0:7040"` auf allen
Netzen des Rechners, eine eigene Adresse (`"192.168.1.20:7040"`) nur in diesem Netz, 7040, wenn
der Port fehlt, und nur dieser Rechner, wenn der Eintrag leer ist oder fehlt. Der Core folgt
einer Änderung, während er läuft. `--listen <Adresse>` legt die Adresse stattdessen für diesen
Lauf fest, dann wird die Einstellung nicht gelesen (`--install-service --listen` schreibt sie in
den Aufruf des Dienstes). Jeder andere Rechner wird danach mit
`paxon-core --add-client <Name> --qr` zugelassen, beim Systemdienst mit dessen
Einstellungen: `sudo paxon-core --system --add-client <Name> --qr`
(die Schlüssel, die der Dienst liest, liegen in der Datei neben seinen Einstellungen; was root
dort schreibt, bleibt dem Konto des Dienstes). Unter Linux muss der Port in der Firewall offen sein; unter Windows lässt
die Firewall-Regel des Setups den Core in privaten Netzen und Domänennetzen durch.

```toml
[general]
listen = "0.0.0.0:7040"
```

Auch die Server für andere Programme werden dort eingeschaltet (jeder Schlüssel darf fehlen; dies
sind die Vorgaben, bis auf `on`), und `paxon-core --status` sagt, wie es um sie steht:

```toml
[programs.kiss]
on = true
port = 8001      # AGWPE, [programs.agwpe]: 8000
network = false  # true: auch Programme auf anderen Rechnern (ein Passwort gibt es nicht)
allowed = []     # davon nur diese, etwa ["192.168.1.20", "192.168.2.0/24"]; []: alle
radio = ""       # ein Port mit dem Namen, den paxon-core --check zeigt; "": alle
sent = false     # true: die Programme bekommen auch, was Paxon und andere Programme senden
```

### Relay (selbst betreiben)

Mit `paxon-relay` erreicht ein Fenster einen Core hinter NAT: Beide verbinden sich nach außen
zum Relay, das ihre Ende-zu-Ende verschlüsselten Bytes durchreicht und nichts speichert. Es hat
eine eigene Version und eigene Releases (Tags `relay-v<version>`), jedes mit
`paxon-relay-<version>-linux-x86_64.tar.gz` und `paxon-relay-<version>-linux-aarch64.tar.gz`:
dem Programm, seiner systemd-Unit und `relay.toml`;
[packaging/relay/README.md](packaging/relay/README.md) beschreibt die Installation hinter einem
Reverse-Proxy mit TLS: Das Relay selbst spricht unverschlüsselte WebSockets auf Loopback, der
Proxy ergänzt TLS (`wss://`). Das Relay gehört nicht zu den Paketen des Programms.

---

## Aufbau

| Crate | Inhalt |
|---|---|
| `crates/paxon` | Das Fenster `paxon`: Fenster, Dialoge (`src/forms`, ein Modul je Formular) und ihre Logik |
| `crates/paxon-core` | Der Core `paxon-core`: der Server für Fenster und Apps, seine Relay-Anbindung, Benachrichtigungen, die Kommandozeile |
| `crates/paxon-engine` | Der Core in einem Prozess: Geräte, Erweiterungen (Übertragungen, Fernsteuerbefehle, PGP), seine Einstellungen |
| `crates/paxon-link` | Zwischen Fenster und Core: Verbindungen, den lokalen Core finden oder starten, Schlüssel, Zugangszeilen, der Weg durch ein Relay |
| `crates/paxon-system` | Dienste, das Ende der Sitzung, Updates mit Administratorrechten |
| `crates/paxon-backup` | Sicherung, Wiederherstellung und das Diagnosepaket, ZIP-Dateien |
| `crates/paxon-base` | Version, Protokolldatei, Dateinamen, die Startprogramme der gemeinsamen Bibliothek |
| `crates/paxon-shared` | `paxon_nt.dll` / `libpaxon_nt.dylib` der Windows- und macOS-Pakete: Fenster und Core einmal, geladen von kleinen Startprogrammen |
| `crates/paxon-dev` | Entwicklerwerkzeug (Bilder der Formulare, Selbsttests); wird nicht ausgeliefert |
| `crates/proto` | Protokoll zwischen Core und Fenstern: mit Noise verschlüsselte WebSocket-Nachrichten (auch für WebAssembly) |
| `crates/proto-ts` | Die TypeScript-Typen der Protokolle, erzeugt aus dem Rust-Quelltext (für die App Paxon Remote); wird nicht ausgeliefert |
| `crates/paxon-relay` | Der Relay-Server (eigene Version und eigene Releases) |
| `crates/widgets` | Eigene Widget-Schicht: Framebuffer, Zeichnen, Schriften, Fenster, Windows-11-Optik |
| `crates/paxcore` | Kanäle, Verbindungen und ihre Textströme, das Journal der Konsolen |
| `crates/ax25` | AX.25-Layer 2 (reine Logik, ohne Uhr und I/O) |
| `crates/convers` | Der Convers von PaxNet: Benutzer, Kanäle und das Protokoll zwischen den Servern (reine Logik, ohne I/O) |
| `crates/node` | PaxNet, der Knoten: Verbindungen durch ihn, sein Prompt, Baken, FlexNet und NET/ROM (reine Logik, ohne I/O) |
| `crates/devices` | AXUDP, AXIP, KISS-, 6PACK-, SRP- und IPKISS-TNCs, AATiS-USB-Modems, PR430, Direwolf, AGWPE, Soundmodem, Hostmode, FlexNet |
| `crates/soundmodem` | AFSK- und G3RUH-Modulator und -Demodulator mit HDLC, FX.25 und IL2P (reine Logik, ohne I/O) |
| `crates/soundcard` | Die Soundkarte für das Soundmodem: Aufnahme und Wiedergabe |
| `crates/flexnet-api` | Schnittstelle zum PC/FlexNet-Kernel und das Pipe-Protokoll des Hilfsprogramms |
| `crates/flexnet-helper` | `paxon-flexnet`: 32-Bit-Hilfsprogramm, das `flxapi32.dll` lädt |
| `crates/transfer` | AutoBIN, DIDADIT, YAPP, 7Plus, GoText, Textübertragung, BinSplit |
| `crates/services` | Fernsteuerbefehle, Klänge, Benachrichtigungen, Zugriff auf die Soundkarte, PGP |
| `crates/stationdb` | Stationsdatenbank |
| `crates/config` | Einstellungsdateien und der Import der Delphi-Einstellungen |
| `crates/cp1252` | Windows-1252 (Dateien der Delphi-Version, Stationen, die Latin-1 senden) |
| `crates/delphi` | Formate der Delphi-Version, die mehrere Crates lesen oder schreiben |
| `crates/paxtypes` | Typen, die sich Einstellungen, Stationsdatenbank, Dienste und Core teilen |
| `crates/pxtext` | Text, wie Paxon ihn sendet: Steuerzeichen, Zeilenumbruch, sein Prompt |
| `crates/locale` | Die Formate des Benutzers für Datum, Uhrzeit und Zahlen |
| `crates/tempname` | Neue Dateien mit eindeutigen Namen, temporäre Dateien |
| `crates/i18n` | Die Texte auf Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch (`texts/de.toml`, `en.toml`, `fr.toml`, `es.toml`, `it.toml`, `pt.toml`, `nl.toml`) |
| `crates/update` | Die Suche nach neuen Versionen bei GitHub, ihr Download und ihre Installation |

Das Handbuch liegt in `handbook/`: eine Markdown-Datei je Seite auf Deutsch und Englisch,
`toc.json` mit Reihenfolge und Adressen und die Zeichnungen. paxon.app zeigt es an; die Bilder der
Fenster darin zeichnet das Programm selbst.

Die Konsolenschrift `Paxon.fon`, die Bilder und die Icons liegen in `resources/` und werden von
`crates/paxon/build.rs` in das Programm eingebaut.

Ein Formular ist ein Modul von `crates/paxon/src/forms`, dessen `build` die Steuerelemente mit
den Texten einer Sprache anordnet; die Texte sind Schlüssel der Kataloge (`[form.<module>]`).
Deutsch ist das Original: `de.toml` enthält jeden Text, die anderen Kataloge übersetzen sie
nur, und was dort fehlt, erscheint auf Deutsch. Texte mit Argumenten haben Platzhalter `{}`
(`{0}` für das erste Argument, `{:02}` für zwei Ziffern; `crates/i18n/src/format.rs`).

Dialoge und Menüs werden in Segoe UI 9 gezeichnet (`widgets::font::DIALOG_FONT`): in der des
Systems (Windows), sonst im eingebauten Selawik, Microsofts freier Schrift mit den Maßen von
Segoe UI. Zeichen, die Selawik fehlen, kommen aus Paxon Modern. Die Tests messen jeden Text in
Selawik und, wo das System sie hat, in Segoe UI. `PAXON_FONTS` nennt ein Schriftverzeichnis, das
zuerst durchsucht wird; `PAXON_FONTS_ONLY=1` lässt die Schriften des Systems weg (die CI zeichnet
nur mit den eingebauten).

Die Produktversion wird nur in der `Cargo.toml` im Wurzelverzeichnis festgelegt (`version` in
`[workspace.package]`, MAJOR.MINOR.BUILD, derzeit 4.0.4057); `crates/paxon-base/src/version.rs` und
die Paketierungsskripte (`packaging/version.sh`, `version.ps1`) lesen sie dort. Eine neue Version
ändert auch `Cargo.lock` (`cargo metadata` oder jeder Build ohne `--locked` schreibt sie).

## Bauen

```
cargo build
cargo test
cargo run -p paxon-dev -- --render settings --page 0 --out out/settings.png --show
cargo run -p paxon-dev -- --render-all out/all --lang EN
cargo run -p paxon-dev --release -- --handbook out/handbook
```

Die Entwicklermodi sind das eigene Programm `paxon-dev` (`crates/paxon-dev`), das die Pakete
nicht mitliefern; `paxon` selbst kennt nur `--config`, `--lang`, `--import-registry`,
`--import-reg` und `--version`. `--render` zeichnet ein Formular so, wie es beim Öffnen
erscheint (beim Einstellungsdialog mit der Seite `--page` ausgefüllt), `--show` öffnet es in
einem Fenster; die Bilder sind die Sichtprüfung eines Formulars. `--handbook` zeichnet die
Bilder des Handbuchs. Maßstab für die Formulare ist Paxon NT, nicht die Delphi-Version.
`crates/paxon/tests/texts.rs` prüft in jeder Sprache, dass die Texte in ihre Steuerelemente
passen und die Zugriffstasten eindeutig sind, `spacing.rs` die Abstände zwischen den
Steuerelementen und dass sie auf gemeinsamen Linien stehen, `handbook.rs` die Seiten des
Handbuchs (mit `--features scenes`). Vor einem Commit: `cargo fmt --all` und `cargo clippy
--workspace --all-targets --locked --features services/audio -- -D warnings` (die CI prüft
beides).

### FlexNet-Hilfsprogramm (Windows)

`flxapi32.dll` von PC/FlexNet ist eine 32-Bit-DLL, die das 64-Bit-Programm `paxon.exe` nicht
laden kann. Paxon NT startet das Hilfsprogramm `paxon-flexnet.exe` (Crate
`crates/flexnet-helper`) und reicht die Kernel-Aufrufe über dessen stdin/stdout weiter. Die DLL
legt ihren gemeinsamen Speicher im Namensraum `Global\` an, und das braucht Administratorrechte;
läuft Paxon NT ohne sie, startet es das Hilfsprogramm noch einmal mit ihnen (eine UAC-Abfrage je
Start des Geräts) und spricht über zwei benannte Pipes mit ihm, während Paxon NT selbst ohne sie
weiterläuft. Es wird für i686 gebaut und neben `paxon.exe` gelegt:

```
rustup target add i686-pc-windows-msvc
cargo build -p flexnet-helper --target i686-pc-windows-msvc --release
copy target\i686-pc-windows-msvc\release\paxon-flexnet.exe target\debug\
```

In Debug-Builds nennt die Umgebungsvariable `PAXON_FLEXNET_HELPER` ein Hilfsprogramm an anderer
Stelle (ein Release-Build nimmt immer das neben dem Programm). Das einfache `cargo build` baut
das Hilfsprogramm auch für den Host (64 Bit): Das reicht für die Tests (`paxon-flexnet --fake`
stellt einen Kernel im Speicher bereit), kann aber die DLL nicht laden. Ist
`PAXON_FLEXNET_TEST_HELPER` auf das i686-Hilfsprogramm gesetzt, läuft
`cargo test -p flexnet-helper` gegen dieses.

## Pakete bauen

Skripte in `packaging/` (ein Verzeichnis je System), Ausgabe in `out/` (bereitgestellte Dateien
in `out/stage`). `<version>` und `<release>` sind die Release-Version VERSION.BUILD aus
der `Cargo.toml` im Wurzelverzeichnis (4.0.4057); nur die Windows-Programme tragen die vierteilige
Dateiversion (4.0.0.4057).

| System | Befehl | Ergebnis |
|---|---|---|
| Windows | `pwsh packaging/windows/build.ps1` | `Paxon-<version>-windows-x64-setup.exe` (NSIS, `paxon.nsi`) und `Paxon-<version>-windows-x64.zip` |
| Windows 7 | `pwsh packaging/windows/win7.ps1` | `Paxon-<version>-windows7-x86-setup.exe` (`paxon.nsi` mit `X86`, nach `Program Files\Paxon NT`) und `Paxon-<version>-windows7-x86.zip`: für i686 gebaut mit YY-Thunks und VC-LTL5 (in festen Versionen heruntergeladen), für Windows 7 SP1 und neuer |
| Linux | `packaging/linux/build.sh [--no-audio] [--no-deb] [--appimage] [--arch] [--rpm] [--target i686-unknown-linux-gnu\|armv7-unknown-linux-gnueabihf]` | `Paxon-<version>-linux-<arch>.tar.gz`, `paxon_<version>_<arch>.deb` und `paxon-core_<version>_<arch>.deb`, optional AppImage, Arch-Pakete `paxon-<release>-1-<arch>.pkg.tar.zst` und `paxon-core-<release>-1-<arch>.pkg.tar.zst` und rpms `paxon-<release>-1.<arch>.rpm` und `paxon-core-<release>-1.<arch>.rpm`; `<arch>` ist die des Rechners, `x86_64`, `aarch64`, `i686` oder `armv7` (`amd64`, `arm64`, `i386` oder `armhf` beim .deb); `--target` baut das i686- oder armv7-tar.gz und die .debs über Kreuz auf x86_64 (armv7 mit `arm-linux-gnueabihf-gcc`, `packaging/linux/armhf-tools.sh` richtet Ubuntu dafür ein, für die ALSA-Bibliothek mit 64-Bit-`time_t` ab Debian 13, `third_party/alsa`; i686 und armv7 haben kein AppImage, Arch-Paket oder rpm) |
| Arch Linux (AUR) | `packaging/arch/PKGBUILD` mit `makepkg` | baut die Quellen des Release als Split-Paket `paxon` und `paxon-core`; `packaging/arch/build.sh` probiert es in einem Arch-Container aus |
| macOS | `packaging/macos/build.sh [--universal] [--dmg]` | `Paxon-<version>-macos-<arch>.zip` mit `Paxon.app`, optional `.dmg` |
| Relay | `packaging/relay/build.sh` (Linux) | `paxon-relay-<Relay-Version>-linux-<arch>.tar.gz` mit `paxon-relay`, seiner systemd-Unit, `relay.toml` und `README.md` |

Die Skripte bauen mit dem Profil `dist` (Release mit vollem LTO und einer Codegen-Unit, je
Programm etwa 1 MB kleiner; `target/dist`, `target/<target>/dist`); `--no-build` (Windows
`-NoBuild`) verpackt, was dort bereits liegt.

**Windows** braucht NSIS 3 (`makensis` im PATH oder in `Program Files (x86)\NSIS`) und das
Rust-Target `i686-pc-windows-msvc` für das FlexNet-Hilfsprogramm. Der Installer bietet Deutsch,
Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch, die MIT-Lizenz je Sprache, Startmenüordner, Desktopsymbol, Dateitypen
(`.pxd`, `.pxf`, `.pxi`, `.pxs` mit dem Dokumentsymbol) und einen Deinstaller mit „Einstellungen
beibehalten“ oder „Komplett deinstallieren“. Er installiert das 64-Bit-Programm nach
`Program Files\Paxon` mit eigenem Deinstallationseintrag in der 64-Bit-Ansicht der Registry,
sodass eine installierte Delphi-Version (`Program Files (x86)\Paxon`) erhalten bleibt. Inhalt:
`paxon.exe`, `paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, `README.txt`, `LICENSE.md`,
`IBMPlexMono-LICENSE.txt`, `Selawik-LICENSE.txt`. `paxon.exe` und `paxon-core.exe` sind kleine
Starter (Features `paxon/shared`, `paxon-core/shared`) von `paxon_nt.dll` (Crate `paxon-shared`),
die Fenster und Core einmal enthält, mit den Formularen, Schriften und Klängen, und in ihrem
Prozess läuft. `7z l out\Paxon-<version>-windows-x64-setup.exe`
listet sie auf. Die Option, den Core als Dienst einzurichten, und seine Firewall-Regel stehen
unter „Fenster und Core“. Ein laufendes Fenster oder ein laufender Core wird für die Installation
von selbst beendet, Einstellungen und Links bleiben erhalten (`paxon-core --close-running`);
danach läuft ein Core, der ohne Fenster lief, wieder, und ein Fenster mit der letzten Seite des
Setups („Paxon ausführen“ ist dann angehakt).

**Linux** braucht `libasound2-dev` für Klang (`--no-audio` baut ein stummes Programm) und
`dpkg-deb` für das .deb (`dpkg-shlibdeps` aus `dpkg-dev` trägt die Bibliotheksversionen ein);
`cargo build` lädt nichts herunter. Aus einem Build entstehen zwei Pakete, aus den Bäumen in
`out/stage/linux/pkg`: `paxon-core` installiert `/usr/bin/paxon-core`, die systemd-Units
(`packaging/linux/paxon-core.service`, `paxon-core.user.service`), `sysusers.d`, `tmpfiles.d`
und die udev-Regel und hängt nur von glibc, libgcc und libasound ab; seine Skripte
(`paxon-core.postinst`, `paxon-core.prerm`) starten einen laufenden Dienst beim Update neu und
halten ihn beim Entfernen an. `paxon` installiert `/usr/bin/paxon`, die `.desktop`-Datei und
die hicolor-Icons und hängt von `paxon-core` derselben oder einer neueren Version, libasound2
(mit Klang) und den X11- bzw. Wayland-Bibliotheken ab. `--arch` packt dieselben Dateien mit nfpm
(`packaging/linux/nfpm.yaml`, `nfpm-core.yaml`) als Arch-Pakete, mit den Abhängigkeiten aus
`packaging/arch/PKGBUILD`, und `--rpm` als rpms für Fedora und openSUSE, die die Bibliotheken
über ihren Soname anfordern. Für ein neues Release braucht das PKGBUILD die
neue `pkgver` und die Prüfsumme des Tag-Archivs; `arch-pkgbuild.yml` setzt beides (siehe unten).

Die AppStream-Metadaten (`packaging/linux/app.paxon.Paxon.metainfo.xml`, App-ID
`app.paxon.Paxon`) führen die Releases auf; der Release-Workflow prüft, dass ihr neuestes
`<release>` VERSION.BUILD ist.

**macOS**: Bundle-ID `app.paxon.Paxon`, Icon mit `iconutil` erstellt; das Fenster
`Contents/MacOS/paxon` und der Core `Contents/MacOS/paxon-core` sind Starter von
`Contents/Frameworks/libpaxon_nt.dylib`, wie unter Windows; der LaunchAgent des Core `Contents/Library/LaunchAgents/app.paxon.core.plist`. Das dmg entsteht mit
[dmgbuild](https://github.com/dmgbuild/dmgbuild) (`python3 -m pip install dmgbuild`, ab macOS 14;
der Release-Workflow legt es in `packaging/macos/dmgbuild-requirements.txt` fest): ein Fenster mit
Paxon und einer Verknüpfung zu Programme auf einem Hintergrund mit Pfeil (`dmg-settings.py`; den
Hintergrund zeichnet `dmg-background.py`, das Pillow braucht).

**Signieren** ist vorbereitet, geschieht aber nicht ohne Zugangsdaten: Windows signiert
`paxon.exe`, `paxon-core.exe`, `paxon_nt.dll`, `paxon-flexnet.exe`, den Deinstaller und das Setup, wenn `SIGN_THUMBPRINT` ein
Zertifikat in `CurrentUser\My` nennt (`packaging/windows/sign.ps1`; `SIGN_TIMESTAMP`,
`SIGNTOOL` optional). macOS signiert mit `MACOS_SIGN_IDENTITY` und notarisiert mit dem
notarytool-Schlüsselbundprofil `MACOS_NOTARY_PROFILE` oder einem API-Schlüssel von App Store
Connect (`APPLE_API_KEY_FILE`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`).

## CI und Releases

`.github/workflows/ci.yml` prüft jeden Push: `cargo fmt --check` (`rustfmt.toml`), `cargo deny
check` (`deny.toml`), Clippy mit `-D warnings` und die Tests unter Windows, Linux (x64, arm64
und i686, Letzteres über Kreuz auf x64 gebaut; armv7 über Kreuz gebaut und nur mit Clippy
geprüft) und macOS sowie, dass alle Formulare auf allen fünf bitgleich gezeichnet werden und
das Protokoll für WebAssembly baut; außerdem zeichnet sie die Bilder des Handbuchs, richtet den
Core als Dienst ein (Windows- und Linux-Systemdienst, macOS-LaunchAgent) und spricht mit ihm.

`.github/workflows/release.yml` baut die Pakete mit den obigen Skripten: Windows-Installer und
-Zip (x64 und Windows 7 x86), macOS-Universal-dmg, Linux-tar.gz und AppImage sowie die .deb-,
.rpm- und Arch-Pakete von `paxon` und `paxon-core` für x86_64 und aarch64 (jeweils auf einem
Runner dieser Architektur), tar.gz und die .debs für i686 (über Kreuz auf x64-Ubuntu 22.04
gebaut) und armv7 (über Kreuz auf x64-Ubuntu 24.04 gebaut, für die Prüfungen unter qemu
gestartet): 27 Dateien und `SHA256SUMS.txt`. Das Relay erscheint getrennt davon über
`.github/workflows/relay.yml` (Tags `relay-v<Version>`).
`.github/workflows/arch.yml` baut das PKGBUILD aus dem Checkout in einem Arch-Container, wenn
sich die Paketierung oder die Abhängigkeiten ändern. Das Pushen eines Tags `vVERSION.BUILD`
(die Version in `Cargo.toml`, derzeit `v4.0.4057`) wartet auf den CI-Lauf desselben Commits auf
`main` (ohne einen führt es die Prüfungen selbst aus), signiert (Certum
SimplySign unter Windows, Developer ID und Notarisierung unter macOS) und legt einen
Release-Entwurf mit den Paketen, `SHA256SUMS.txt` (jede darin genannte Datei mit ihrer
Build-Herkunft beglaubigt, `gh attestation verify <datei> --repo udvlp/Paxon-NT`) und den
Hinweisen aus
`packaging/release-notes.md` an, vorneweg „What's new“ aus
`packaging/whats-new/VERSION.BUILD.md` (ein Tag ohne diese Datei schlägt fehl). Die Secrets liegen in der Umgebung `release` (siehe die
Kommentare im Workflow); ein Tag ohne sie schlägt fehl. Von Hand gestartet, baut der Workflow nur
die Pakete als Artefakte, unsigniert (unter macOS ad hoc signiert), wo die Secrets fehlen.
`.github/workflows/homebrew.yml` zieht den Cask `Casks/paxon.rb` in
[udvlp/homebrew-tap](https://github.com/udvlp/homebrew-tap) bei jedem veröffentlichten Release
nach (Version und SHA-256 des dmg), mit dem Token `HOMEBREW_TAP_TOKEN` der Umgebung `homebrew`.
`.github/workflows/arch-pkgbuild.yml` zieht `packaging/arch/PKGBUILD` und `.SRCINFO` auf `main`
bei jedem veröffentlichten Release nach (`pkgver`, `pkgrel` 1 und SHA-256 des Tag-Archivs) und
committet sie als „Arch: PKGBUILD for VERSION.BUILD“.

---

## Lizenz

Paxon NT steht unter der **MIT-Lizenz**, siehe [LICENSE.md](LICENSE.md).

Die eingebaute Konsolenschrift Paxon Modern (die „moderne Schrift“) ist IBM Plex Mono Medium
(© 2017 IBM Corp.) mit dem alternativen g, ß, # und l ihrer Stilsätze als üblichen Zeichen,
umbenannt, weil die Lizenz den Namen „Plex“ vorbehält; dieselbe Datei wie die von Delphi-Paxon,
dort von `Tools/MakeModernTtf.py` erzeugt. Sie steht unter der SIL Open Font License 1.1, siehe
[resources/fonts/IBMPlexMono-LICENSE.txt](resources/fonts/IBMPlexMono-LICENSE.txt); die Pakete enthalten sie als
`IBMPlexMono-LICENSE.txt`.

Die eingebaute Dialogschrift Selawik (© 2015 Microsoft Corporation, mit dem vorbehaltenen
Schriftnamen Selawik), Microsofts freier Ersatz für Segoe UI mit deren Maßen, zeichnet Dialoge
und Menüs, wo das System kein Segoe UI hat (macOS, Linux). Sie steht unter der SIL Open Font
License 1.1, siehe [resources/fonts/Selawik-LICENSE.txt](resources/fonts/Selawik-LICENSE.txt);
die Pakete enthalten sie als `Selawik-LICENSE.txt`.

Die FlexNet-Schnittstelle folgt den C-Headern von FlexNet (DK7WJ). Die AX.25-Schicht bildet das
Layer-2-Verhalten von TheFirmware 2.7b (NORD><LINK) nach, ohne dessen Code zu übernehmen.

## Autor

Copyright 1996–2026 Ulf Haueisen, DG1FAZ, <ulf@paxon.app>
