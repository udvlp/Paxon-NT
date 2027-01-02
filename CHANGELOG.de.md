# Neuerungen in Paxon NT

[English](CHANGELOG.md)

Paxon NT 4.0, die neue Rust-Version des Packet-Radio-Terminals: Es sieht aus wie das alte
Paxon, läuft jetzt aber unter Linux, macOS und Windows. Jede Version mit ihren Änderungen, die
neueste zuerst, wie in den (englischen) Release-Notizen auf GitHub
(<https://github.com/udvlp/Paxon-NT/releases>).

## Paxon NT 4.0.4074 (Build 4074, 2027-01-02)

Änderungen seit 4.0.4073.

- PaxNet: Der Sysop legt am Prompt mit `ATTACH` Ports an und entfernt sie mit `DETACH`, auch über Funk:
  AXUDP, AXIP, IPKISS, 6PACK, KISS, SRP, TNC7multi, PR430, AATiS-Modems, Direwolf und AGWPE.
  `ATTACH ?` zeigt die seriellen Schnittstellen des Rechners.
- PaxNet: Änderungen auf Probe übernimmt `COMMIT`, das `OK` ersetzt. `ROLLBACK` nimmt sie sofort zurück,
  `PENDING` zeigt sie mit der Restzeit.
- AXUDP-Userzugang: Auf Wunsch melden sich Stationen mit Rufzeichen und Passwort an (Eigenschaften des
  Geräts, Seite Anmeldung; ab Werk aus). Bis zum `LOGIN` hat eine Station nur den Prompt von PaxNet:
  keine Connects weiter, kein Digipeating, kein Convers, keine Mailbox.
- PaxNet: Fällt bei einem Connect durch den Node eine Seite weg, hält er die andere an, bis sie den Rest
  hat. Was sie in dieser Zeit sendete, wurde bisher quittiert und ging verloren.
- TXDELAY, Persistenz, Slottime und Vollduplex lassen sich ändern, ohne dass Verbindungen enden, auch
  mit `P T`, `P P` und `P W` von PaxNet; beim Soundmodem gilt das auch für den Sendepegel. Nur ein
  AATiS-Modem und ein TNC mit IPKISS werden weiterhin neu geöffnet. Geänderte AX.25-Parameter gelten
  auch für bestehende Verbindungen.
- Zwei Geräte auf einem Funkkanal stören sich nicht mehr: Eines antwortet, das andere hört mit und
  springt ein, wenn das erste die Gegenstation nicht hört. Einzustellen ist nichts.
- TXTAIL ist keine Einstellung mehr und immer 0; ein früher gesetzter Wert gilt nicht mehr.
- 6PACK: Ein neues Gerät beginnt mit 150 statt 250 ms TXDELAY. Vorhandene Geräte behalten ihren Wert.
- KISS: eine Vorlage für den eingebauten TNC des Kenwood TS-2000, am Funkgerät noch nicht erprobt,
  Rückmeldungen sind willkommen.
- Soundkarten, Soundchips für die PTT und AATiS-Modems, die du bei offenen Eigenschaften eines Geräts
  ansteckst, erscheinen von selbst in der Liste.
- Auf Verbindungen, die du selbst aufgebaut hast, beginnt die Antwort auf `//echo` mit `> `, damit eine
  Mailbox sie nicht als Befehl versteht.
- Linux: Die Pakete für 32-Bit-ARM laufen auch unter Debian 12 und Raspberry Pi OS „bookworm“.

## Paxon NT 4.0.4073 (Build 4073, 2027-01-01)

Änderungen seit 4.0.4072.

- Robust Packet: Paxon liest schwächere Pakete. Bei Rauschen gewinnt der Empfänger mit R300 0,5 dB und
  mit R600 0,3 dB: Für R300 genügen etwa -8,5 dB (in 3 kHz), für R600 -3 dB. Im Kanal „poor“ von
  ITU-R F.520 verliert R300 bei -6 dB halb so viele Pakete, R600 bei 3 dB ein Fünftel
  weniger.
- Robust Packet: Ein Sender, der driftet, oder eine Soundkarte mit ungenauem Takt kostet viel weniger
  Pakete, vor allem lange.
- Robust Packet: Bei gleicher Spitzenleistung (PEP) ist dein Signal noch einmal 0,3 dB besser, soweit
  eine Simulation das sagen kann auch für andere Programme und Modems, und es ist schmaler. Die
  mittlere Leistung steigt auf 3,5 dB unter PEP (45 W bei 100 W PEP): Achte darauf, dass die ALC nicht
  regelt und der Sender das verträgt.
- Robust Packet: Rauschen allein belegt den Kanal kaum noch, und ein Paket wird strenger geprüft, bevor
  Paxon es weitergibt: In seltenen Fällen konnte 4.0.4072 ein falsches liefern.
- Die Werte stammen aus einer Simulation; mit WinRPR und Modems von SCS ist es noch nicht erprobt,
  Rückmeldungen sind willkommen.
- PaxNet: Mit einem eigenen Befehl `M` bleibt die eingebaute Mailbox erreichbar, als `MA`. Der Hinweis
  in den Einstellungen und das Handbuch sagen das jetzt.

## Paxon NT 4.0.4072 (Build 4072, 2026-12-31)

Änderungen seit 4.0.4071.

- Robust Packet: Bei gleicher Spitzenleistung (PEP) ist dein Signal mit R300 1,7 dB und mit R600
  1,3 dB besser. Paxon begrenzt die Spitzen der Hüllkurve stärker, auf 4 dB über der mittleren
  Leistung, und das Signal bleibt in seinem Kanal. Bei gleichem Pegel ist die mittlere Leistung rund
  2 dB höher: Achte darauf, dass die ALC nicht regelt und der Sender das verträgt. Die Werte stammen
  aus einer Simulation; mit WinRPR und Modems von SCS ist es noch nicht erprobt, Rückmeldungen sind
  willkommen.
- Robust Packet: Lange Pakete liest Paxon jetzt so weit hinunter wie kurze. 4.0.4071 gab viele davon
  bei schwachem Signal auf, vor allem mit R600.
- Robust Packet: Ein Paket, das nicht lesbar ist, hält das Soundmodem nicht mehr eine Sekunde oder
  länger auf.
- Robust Packet: Mit dem neuen Signal empfiehlt Paxon R600 bei Rauschen ab etwa -1 dB.
- Berichtigt: Der für 4.0.4071 genannte Gewinn bei Fading gilt dort, wo ein Drittel bis die Hälfte der
  Pakete verloren geht. Wo nur wenige verloren gehen, ist er klein.

## Paxon NT 4.0.4071 (Build 4071, 2026-12-31)

Änderungen seit 4.0.4070.

- Robust Packet: Paxon dekodiert schwache Pakete iterativ (Turbo) und verfolgt dabei die Phase jedes
  Trägers über alle Symbole. Bei Rauschen liest es R300 und R600 noch 2,5 dB tiefer als bisher: Für
  R300 genügen etwa -7,5 dB (in 3 kHz), für R600 -3 dB. Bei Fading beträgt der Gewinn rund 2,5 dB für
  R300 und 1,5 dB für R600. Die Werte stammen aus einer Simulation (`crates/soundmodem/rpr.md`);
  Rückmeldungen aus dem Funkbetrieb sind willkommen.
- Robust Packet: Paxon empfiehlt der Gegenstation R600 schon 1,5 dB früher als bisher.
- Skripte und KI-Agenten bedienen den laufenden Core: `paxon-core --mcp` spricht das Model Context
  Protocol, `paxon-core --api` JSON-Zeilen. Sie lesen den Zustand, bauen Verbindungen auf, tauschen
  Text und Dateien aus und trennen, nur unter den eigenen Rufzeichen und mit höchstens zehn Connects
  und Pings je Minute.
- Ansicht › Wasserfall zeigt die eigene Aussendung, während das Soundmodem sendet, und das Bild läuft
  gleichmäßig.
- PaxNet: `MAILBOX`, kurz `M`, führt in die Mailbox. `MYCALL` heißt kurz jetzt `MY`, und zwar an jedem
  Knoten: Ohne Mailbox ist `M` kein Befehl.
- PaxNet: Eine Station, die sich nur als FlexNet-Knoten ankündigt, gilt erst als einer, wenn sie ihr
  Init gesendet hat. Bis dahin bekommt sie den Prompt und macht nach einer Minute anderen Platz.
- AX.25: Eine Station, die nicht empfangsbereit ist (`RNR`), wird nach 10 s gepollt, dann immer
  seltener. Eine Verbindung, die nach ihren Daten enden soll, endet, wenn die Station 10 Minuten lang
  nichts abgenommen hat.
- Linux und macOS: Eine serielle Schnittstelle und ein Link auf sie (`/dev/serial/by-id/...`) gelten
  als eine Schnittstelle, auch für die PTT.
- Behoben: Die Liste der empfangenen Dateien eines Cores auf einem anderen Rechner ist leer statt ein
  Fehler, solange noch keine empfangen wurde.

## Paxon NT 4.0.4070 (Build 4070, 2026-12-31)

Änderungen seit 4.0.4069.

- PaxNet antwortet am Prompt, im Convers und in der Mailbox in einer Form: Meldungen beginnen mit
  `*** `, klein geschrieben und ohne Punkt, ein Syntaxfehler lautet `*** usage: ...`, ein
  unbekanntes Wort `*** unknown command XYZ, H for help`. Vor jedem Prompt und um mehrzeilige
  Antworten steht eine Leerzeile, und was ungefragt kommt (`TALK`, neue Post, eine späte Antwort von
  `FIND`), steht für sich. Zeitpunkte lauten `24.12.26 14:05`, Dauern `5m`, `4h05m` oder `3d04h`;
  der Knoten verabschiedet sich mit `73 de DB0XYZ`.
- PaxNet: `HELP` schreibt von jedem Befehl die Buchstaben groß, die genügen (`MHeard`), im Convers
  zeigt `/help who` die Zeilen zu einem Befehl, und jeder Befehl steht in seiner Hilfe.
- PaxNet nimmt die Wörter seiner anderen Teile an: `BYE`, `EXIT`, `MSG` und `WHO` am Prompt, auch
  mit `/` vor einem Befehl; `EXIT`, `TALK`, `WHO`, `VERSION`, `USERS *` und `CONVERS` in der
  Mailbox, wo `R12` wie `R 12` gilt; `/mail` führt aus dem Convers direkt in die Mailbox, und eine
  Zeile nur aus `quit` oder `help` geht nicht mehr an den Kanal. Keine Kurzform bedeutet etwas
  anderes als bisher.
- PaxNet: Eine leere Zeile bricht am Prompt eine Antwort ab, die noch läuft. `WIDTH` und `CHARSET`
  (im Convers `/width`, `/charset`) gelten für den ganzen Knoten und bleiben je Rufzeichen
  gespeichert: Unter 80 Spalten bricht der Knoten seine Antworten an Leerzeichen um, die Listen der
  Mailbox werden auf die Breite gekürzt, und die Zeilen von `TALK` und `MSG` kommen im Zeichensatz
  des Lesers an.
- PaxNet mit FlexNet: Fällt ein Weg aus, laufen Ziele nicht mehr im Kreis, und der Ersatzweg gilt
  schneller. Links mit vielen Wiederholungen oder häufigen Ausfällen kosten mehr, ein Link zu
  FlexNet gilt nach einem Ausfall nicht mehr lange als teuer, und schlechte Nachrichten gehen vor. Ein
  Verbindungswunsch, der im Kreis läuft oder dessen Link beim Aufbau ausfällt, nimmt einmal einen
  anderen Weg.
- Das Fenster von Paxon läuft auch in einem Desktop-Browser, ohne Installation: desktop.paxon.app. Den
  Core auf dem Funkrechner erreicht es über ein Relay, mit einer Zugangszeile dieses Rechners. Für
  Handys gibt es Paxon Remote.
- Hinzufügen in den Geräte-Einstellungen beschreibt die gewählte Geräteart: für welche TNCs, Modems
  und Programme sie da ist und was sie voraussetzt. Die Gerätearten KISS und Direwolf heißen jetzt
  KISS seriell und KISS über TCP, da letztere jedes Programm und jeden TNC mit KISS über TCP
  erreicht.
- Geräte lassen sich in ihrer Liste an eine andere Stelle ziehen.
- Das Soundmodem beherrscht Robust Packet für Kurzwelle, R300 und R600, wie die Modems von SCS:
  AX.25 auf acht Trägern mit einer Fehlerkorrektur, die noch deutlich unter dem Rauschen
  funktioniert. Empfangen werden beide Geschwindigkeiten, und Verbindungen wählen von selbst die
  schnellere, wo der Empfang es zulässt. Mit einem Modem von SCS noch nicht erprobt.
  AFSK mit 300 Baud entfällt: Ein so eingestelltes Soundmodem läuft mit R300 weiter.
- Soundmodem: Bei 1200 Baud lassen sich 2200 Hz um bis zu 12 dB lauter oder leiser senden als 1200 Hz,
  für Funkgeräte, deren Mikrofonanschluss den höheren Ton dämpft.
- Ansicht › Wasserfall zeigt das Spektrum der Aufnahme des Soundmodems über die Zeit, mit Marken am
  Platz seines Signals: eine Hilfe beim Abstimmen, vor allem bei Robust Packet.
- Bei mehreren Rechnern in der Liste der Menüzeile bietet der Dialog Verbinden die Stationen und
  Rufzeichen an, die auf dem Rechner zuletzt benutzt wurden, mit dem das Fenster arbeitet. Die
  bisherige Liste erhält der Rechner, mit dem Paxon beim ersten Start arbeitet.
- Die Knöpfe der Geräte in den Einstellungen stehen in einer Reihe unter der Liste, die dadurch
  breiter geworden ist.
- Screenreader lesen und bedienen das Fenster und alle Dialoge: unter Linux über AT-SPI, unter macOS
  über VoiceOver, unter Windows über UI Automation. Solange Paxon vorn ist, wird neuer Text des
  angezeigten Kanals vorgelesen. Im Browser geht das nicht.
- Die Buchstaben der Programmschrift stehen im Browser und überall, wo Text in Grau geglättet wird,
  in gleichmäßigem Abstand, etwa in `mm` oder `bt`.
- Die Felder für Texte in den Einstellungen, bei den Stationen und bei PaxNet brechen lange Zeilen um;
  gesendet werden die Zeilenenden wie eingegeben. Die Texte von PaxNet verlieren keine Leerzeilen am
  Ende mehr.
- Die Fenster zeichnen nur, was sich geändert hat; die Einstellungen erscheinen im dunklen Design bei
  hoher Skalierung schneller.
- Behoben: Die klassische Schrift der Konsolen mit 300 % auf einem Bildschirm mit 300 % und mehr
  beendet Paxon nicht mehr. Enter in der offenen Liste eines Kombinationsfelds behält das Getippte.
  Eine Markierung endet auch, wenn die Maustaste über einer Leiste losgelassen wird. Felder, die
  gesperrt werden, während sie den Fokus haben, nehmen keine Eingaben mehr an. Unter Linux bleibt in
  einem Dialog kopierter Text nach dessen Schließen erhalten.
- Das Fenster erhält zuerst die letzten Zeilen aller Kanäle und danach die älteren: Über ein Relay
  haben alle Kanäle nach wenigen Sekunden ihren Text.
- Fenster und Core komprimieren längere Nachrichten, bevor sie sie verschlüsseln: Über ein Relay
  ist der Text der Konsolen nach dem Verbinden schneller da. Beide brauchen diese Version, mit
  einer älteren geht alles wie bisher.
- Fenster und Core nennen einem Relay ihren Namen und ihre Version, veröffentlichte Builds mit einem
  Siegel: Das Relay unterscheidet in seinem Protokoll Forks und andere Builds von Veröffentlichungen.
  Abgewiesen wird deshalb niemand.

## Paxon NT 4.0.4069 (Build 4069, 2026-12-30)

Änderungen seit 4.0.4068.

- PaxNet hat eine eigene Mailbox, bedient wie DieBox: `MAIL` oder `BBS` am Prompt oder eine eigene SSID
  führt zu persönlichen Nachrichten und Rubriken. Sie ist lokal, nichts wird weitergeleitet, und eine
  persönliche Nachricht sehen nur Absender, Empfänger und Sysop. Dateien gehen mit AutoBIN. Ab Werk ist
  sie aus: „Extras › PaxNet“, Seite „Mailbox“. Über Funk ist sie noch nicht erprobt: Rückmeldungen sind
  willkommen.
- Der Knoten meldet einer Station neue Post beim Connect und am Prompt; `%M` im Text einer Bake nennt
  die Rufzeichen, für die Post liegt. „Datei › Sicherung“ kann die Nachrichten mitsichern.
- Das Terminal erkennt die Mailbox von PaxNet, mit den Tasten für ihre Listen, und danach wieder den
  Knoten.
- Convers: 25 Minuten nach der letzten eigenen Zeile schickt Paxon eine Leerzeile, die niemand sieht,
  damit der Knoten oder Server nicht wegen Untätigkeit trennt. Im Chat von BPQ geschieht das nicht.
- Convers: Server, die hinter den Rufzeichen keinen Doppelpunkt schreiben, werden erkannt, und die
  eigenen Zeilen sehen genauso aus.
- Stationen: Ein geänderter Typ gilt sofort, auch für eine bestehende Verbindung.

## Paxon NT 4.0.4068 (Build 4068, 2026-12-29)

Änderungen seit 4.0.4067.

- Die PACTOR-Modems von SCS sind eine eigene Geräteart, `SCS PACTOR/PR`, unter „Extras › Einstellungen
  › Geräte“: PTC-II, DR-7x00 und DR-9400. Paxon erkennt den Typ und bietet PACTOR und Packet als
  Funkkanäle an; der Dialog stellt Modulation und TXDELAY des Packet-Ports der DR-Modems ein. Ein als
  Hostmode eingerichtetes Modem läuft weiter. Die DR-Modems sind mit Paxon noch nicht erprobt:
  Rückmeldungen sind willkommen.
- Hostmode-Modems im Netzwerk, etwa der DR-9400: Statt der Schnittstelle wird die Adresse mit dem Port
  eingetragen, zum Beispiel `pxdragon-lan:3000`.
- Beim Öffnen eines SCS-Modems schaltet Paxon dessen PTC-II-Kompatibilität aus (`PTCC 0`), ohne das zu
  speichern. Ein Programm, das sie braucht, etwa AirMail, findet sie wieder vor, sobald das Modem
  aus- und eingeschaltet wurde.

## Paxon NT 4.0.4067 (Build 4067, 2026-12-29)

Änderungen seit 4.0.4066.

- Erweiterungen: Ein zusätzliches Modem kann ein eigenes Programm sein. Kopiere seinen Ordner in den
  Ordner `extensions` neben den Einstellungen, dann steht es unter „Extras › Einstellungen › Geräte“
  als Gerät bereit. Nimm nur Erweiterungen, deren Herkunft du vertraust: Das Programm läuft mit den
  Rechten von Paxon.
- Winlink: Paxon beantwortet die Anmeldung an einem RMS-Gateway (`Login [718]:`) mit dem Passwort der
  Station. Eingetragen wird es unter „Extras › Stationen“, Seite „Passwörter“, mit dem neuen Verfahren
  „Winlink“.
- PaxNet: Ein UI-Frame, das der Knoten weiterreicht, geht auf dem Port hinaus, den eine Zahl im Pfad
  nennt. Einen eingetragenen Nachbarn erreicht es auf dessen Port auch, während der Link dorthin nicht
  steht.
- PaxNet: Einem selbst gefundenen FlexNet-Nachbarn sagt sich der Knoten erst an und ruft ihn 5 Sekunden
  später. FlexNet konnte den ersten Anruf für den eines Benutzers halten.
- Dateiübertragung: Die Meldung am Ende nennt die Datei, bei beiden Stationen (Didadit, AutoBin, YAPP,
  7Plus, GoText).
- Einstellungen, die sich nicht lesen ließen, meldet Paxon nur noch einmal statt bei jedem Start, wenn
  das Fenster mit einem Core auf einem anderen Rechner arbeitet.

## Paxon NT 4.0.4066 (Build 4066, 2026-12-29)

Änderungen seit 4.0.4065.

- „Extras › Einstellungen › Geräte › Prüfen“ zeigt, ohne zu senden, was an einem Gerät nicht stimmt und
  was zu tun ist: ob der TNC antwortet, den Pegel des Soundmodems, einen Kanal, der nie frei wird,
  beschädigte Frames, die gehörten Stationen und die Sendedauer. `paxon-core --check --ports` macht
  dasselbe ohne Fenster.
- PaxNet bietet auch über Hostmode-TNCs und PC/FlexNet Zugang: Stationen connecten den Knoten dort und
  erreichen vom Prompt aus Stationen auf dem Kanal. Diese Kanäle sind anfangs ausgeschaltet. Noch nicht
  mit einem TNC oder PC/FlexNet erprobt; Rückmeldungen sind willkommen.
- Die Frage, ob Paxon nach neuen Versionen suchen soll, steht in einem Band über der Konsole statt in
  einem Dialog beim Start.
- Convers: Der Text einer Nachricht beginnt immer nach 10 Zeichen, auch in den Folgezeilen.
- Dienst des Rechners: Wird er erneut eingerichtet, fragt Paxon, ob seine alten Daten bleiben oder
  ersetzt werden. Er behält den Schlüssel für das Relay, andere Rechner finden ihn also wieder. Unter
  Linux wird ein Core, der hängt, neu gestartet.
- Sicherheit: Ein zurückgenommener Schlüssel gilt sofort nicht mehr, auch für einen verbundenen Rechner.
  Dateien mit Schlüsseln lassen sich nicht mehr an andere Rechner oder Stationen senden, und eine
  Station, die ungefragt einen Reconnect meldet, bekommt nicht mehr das Passwort der Station auf dem Weg.
- AX.25 2.2: Eine Verbindung mit einem Fenster von mehr als 7 Frames nutzt es ganz. Mehrere seltene
  Fehler mit einem DAMA-Master, nach einem FRMR und nach einem Neustart des Cores sind behoben.
- PaxNet: Zwei Sysops, die auf einer Frequenz mitlesen, lösen beieinander keine Frames ohne Ende mehr
  aus. Ein Convers-Server, der hängt, wird neu gerufen.
- Mehrere Fenster an einem Core nehmen einander Änderungen an Geräten, Stationen und Baken nicht mehr
  zurück. Eine für eine Station hochgeladene Datei geht nur an diese Verbindung.
- TNCs unter Linux und macOS: Eine serielle Schnittstelle, die hängt oder verschwindet, wird wieder
  geöffnet und blockiert das Gerät nicht mehr. Eine gestörte PTT beendet das Soundmodem nicht mehr.
- Dateiempfang: Die Konsole nennt den Grund, wenn sich eine Datei nicht anlegen oder schreiben ließ. Ein
  voller Datenträger beendet den Core unter Linux und macOS nicht mehr.
- Dialoge, die sich von selbst öffnen, nehmen einem anderen Programm nicht mehr die Tastatur weg. Das
  Mausrad blättert in der offenen Liste eines Auswahlfelds, und ein maximiertes Fenster bleibt
  maximiert, wenn sich die Skalierung seines Bildschirms ändert.
- Windows: Benachrichtigungen kommen auch nach einem Neustart des Explorers wieder. Kann das Setup eine
  Datei nicht ersetzen, bricht es ab und startet den Dienst wieder, statt die Datei auszulassen.
- Linux: Updates von `paxon-core` dauern auf kleinen Rechnern weniger lang und warten, solange ein
  anderes Programm installiert. Ein AppImage lässt sich nicht mehr als Dienst des Rechners einrichten;
  er startete nie.
- Beim Wiederherstellen einer Sicherung werden zuerst alle Dateien geschrieben, dann wird die erste
  ersetzt.
- TNC7multi: TX-Delay und Pegel sind am TNC bestätigt.
- Das Handbuch empfiehlt 6PACK vor KISS für TNCs, die beides können.

## Paxon NT 4.0.4065 (Build 4065, 2026-12-28)

Änderungen seit 4.0.4064.

- „Extras › Ping“ sendet einer Station ohne Verbindung fünf TEST-Frames und zeigt, wie lange jeder bis
  zur Rückkehr brauchte; auch im Kontextmenü der gehörten Stationen. Viele ältere Stationen kennen
  TEST nicht und schweigen.
- Der Dialog „Verbinden“ lässt sich in der Größe ändern und behält sie.
- PaxNet: Der Sysop sieht mit `MODE`, ob ein Port arbeitet und wie lange er schon ausgefallen ist;
  `RESET port` startet einen Port neu, etwa wenn der TNC hängt. `P P` stellt die Persistenz ein,
  `P W` die Slottime.
- PaxNet: weitere Befehle für den Sysop: `PING`, `CAL` zum Kalibrieren eines Ports, `TALK *` für eine
  Zeile an alle auf dem Knoten und `STAT R` zum Zurücksetzen der Zähler.
- PaxNet: Für alle Besucher schickt `TALK` einem anderen Besucher eine Zeile, `PARMS *` zeigt, wie
  viele Frames die Links je Port wiederholen mussten, und `LINKS *` die letzten Laufzeiten der Links
  zu den Nachbarn. `T` allein steht jetzt wie bei FlexNet für `TALK`; `TRACE` ist `TR`.
- AX.25: Verbindungen mit Stationen, die in langen Folgen senden, zum Beispiel LinBPQ, brechen auf
  einem gestörten Kanal nicht mehr wegen einer Bestätigung zur falschen Zeit ab. Rufen sich zwei
  Stationen gleichzeitig mit AX.25 2.2 und 2.0, kommt die Verbindung zustande.
- Paxon merkt sich 30 Tage lang, welche Stationen AX.25 2.2 nicht kennen, und ruft sie gleich auf die
  alte Art.
- KISS: Ein TNC mit ACKMODE, zum Beispiel der NinoTNC, meldet, wann ein Frame ausgesendet ist, wenn
  das in seinen Einstellungen eingeschaltet ist. Auch der KISS-Server für andere Programme kennt
  ACKMODE. Noch nicht an einem TNC erprobt; Rückmeldungen sind willkommen.
- TNC7multi: Die Einstellungen werden einzeln und mindestens zweimal gesendet, weil ein geänderter
  TX-Delay und eine geänderte Modulation ohne Wirkung blieben. Am TNC noch nicht bestätigt;
  Rückmeldungen sind willkommen.

## Paxon NT 4.0.4064 (Build 4064, 2026-12-28)

Änderungen seit 4.0.4063.

- Die Spalten einer Liste lassen sich am Spaltenkopf verschieben, Paxon merkt sich die Reihenfolge. Der
  Mauszeiger zeigt, wo sich die Breite einer Spalte ändern lässt.
- Das Mausrad auf einem Auswahlfeld wirkt jetzt auch, zum Beispiel unter „Ansicht › Funkgerät“ auf
  Betriebsart und Sendeleistung. Bisher änderte sich nur der angezeigte Eintrag.
- PaxNet: `FIND` findet den Weg zu einem weiter entfernten Knoten selbst, wie `CONNECT`; bisher
  erreichte eine solche Suche niemanden. Mit einem Knoten hinter dem Rufzeichen, `FIND DL2ABC DB0ABC`,
  sucht es nur dort.
- PaxNet meldet sich im Convers als `pax-4.0`. Die Links zu Partnern über AX.25 werden nach einer
  Aktualisierung nur noch neu aufgebaut, wenn sich dieser Name ändert, mit dieser Version also noch
  einmal.
- Die Schaltfläche für eine neue Version nennt „Core“, wenn sie einen Core aktualisiert. Die
  Schaltflächen zum Hinzufügen, Entfernen und Verschieben haben schlanke blaue Symbole.

## Paxon NT 4.0.4063 (Build 4063, 2026-12-28)

Änderungen seit 4.0.4062.

- „Ansicht › Funkgerät“ stellt einen PR430 oder ein Quansheng UV-K5 im laufenden Betrieb ein: Frequenz,
  Ablage, Betriebsart und Sendeleistung, dazu die vom Gerät bestätigte Frequenz, S-Meter, DCD und TX.
  Bevor eine Änderung Verbindungen trennt, fragt Paxon nach. Auch eine Änderung dieser Werte in den
  Einstellungen startet das Gerät nicht mehr neu.
- Das Fenster hat Speicherplätze, abrufbar per Doppelklick oder mit Alt und 1 bis 9. Einer mit Station
  stellt das Gerät ein und verbindet, sobald es die Frequenz bestätigt hat. An den Geräten selbst noch
  nicht erprobt; Rückmeldungen sind willkommen.
- Eine neue Version von Paxon erscheint als Schaltfläche in der Menüzeile, links neben dem Rechner,
  statt als Frage. Ein Klick lädt und installiert sie. Dieselbe Schaltfläche aktualisiert einen Core auf
  einem anderen Rechner, der älter ist als das Fenster.
- PaxNet: `HELP` mit einem Befehl erklärt ihn, zum Beispiel `HELP CONNECT`.
- PaxNet: Eine lokale Station mit dem Zeichen `@` wird regelmäßig geprüft, `LINKS` zeigt ihre Laufzeit.
  Wer eine Station ruft, die nicht antwortet, landet früher am Prompt, über AXUDP nach etwa 4 Sekunden
  statt nach 20.
- PaxNet: Die Convers-Links stehen in `LINKS` in denselben Spalten wie die übrigen.
- Linux: Ohne Locale oder mit C oder POSIX startet Paxon auf Englisch, ohne nach der Sprache zu fragen.

## Paxon NT 4.0.4062 (Build 4062, 2026-12-28)

Änderungen seit 4.0.4061.

- Der TNC7multi von IfD Güttner ist eine eigene Geräteart, mit dem Schalter in der Stellung für
  FlexNet: Paxon führt Layer 2 und stellt das Modem des TNC ein, auf jedem System und ohne den Treiber
  des Herstellers. Am Gerät selbst noch nicht erprobt; Rückmeldungen sind willkommen.
- „Extras › Stationen“ öffnet mit der Station der Verbindung auf dem aktiven Kanal. Hat sie keinen
  Eintrag, steht ihr Rufzeichen nach „Hinzufügen“ schon im Eingabefeld.
- PaxNet: Bei den Nachbarn gelten FlexNets Zeichen für Stationen ohne Streckentest, `$` für eine, die
  alle sehen, und `#` für eine, die in `LINKS`, `DESTINATIONS` und `FIND` nur der Sysop sieht.
- Verbindungen über ein Relay oder `wss://`, serielle Schnittstellen, Named Pipes und das AATiS-Modem
  warten auf ihre Daten, statt alle paar Millisekunden nachzusehen: weniger Last, solange nichts
  geschieht, und keine Verzögerung bis zum nächsten Nachsehen.
- Ein Core, der nach einem Absturz neu startet, wird nicht mehr für den abgestürzten gehalten; das
  Fenster konnte ihn deshalb verfehlen.

## Paxon NT 4.0.4061 (Build 4061, 2026-12-27)

Änderungen seit 4.0.4060.

- „Für andere Rechner freigeben“ (bisher „Von anderen Rechnern erreichbar“) rechts in der Menüzeile
  öffnet sich auch für einen Core auf einem anderen Rechner: seine Netzwerkadresse, sein Relay, KISS-
  und AGWPE-Server und die Rechner mit Zugang. Vor einer Änderung, die dieses Fenster aussperren
  würde, fragt Paxon nach.
- Im Dialog „Verbinden“ ist die Station beim Öffnen markiert, Tippen überschreibt sie.
- Linux: Ein Update aus dem Fenster endet nicht mehr mit einem unerwarteten Fehler, wenn das Terminal,
  aus dem Paxon gestartet wurde, schon geschlossen ist. Beim Update auf diese Version kann er noch
  einmal erscheinen: Paxon beenden und neu starten.
- macOS: In der Liste der seriellen Schnittstellen fehlen jetzt die systemeigenen
  (Bluetooth-Incoming-Port, debug-console), und jede andere steht nur noch einmal da, als
  `/dev/cu.*`, nicht mehr auch als `/dev/tty.*`.
- `paxon-core --self-update` installiert die neueste Version durch den laufenden Core, als Dienst ohne
  eigene Administratorrechte.
- PaxNet: `FIND` mit SSID sucht weiter, wenn nur das Rufzeichen im Convers steht, der keine SSIDs
  kennt.

## Paxon NT 4.0.4060 (Build 4060, 2026-12-27)

Änderungen seit 4.0.4059.

- PaxNet: Eigene Befehle des Betreibers am Prompt verbinden zu einer Station, etwa `DX` zum
  DX-Cluster oder `M` zur Mailbox (Extras › PaxNet, Seite Befehle; der Sysop: `WRITE M`).
- PaxNet, Sysop: `MONITOR` (oder `TRACE`) zeigt am Prompt die Frames der Ports, alle oder nur die
  bestimmter Ports und Rufzeichen.
- PaxNet: `FIND` sieht zuerst bei den Verbindungen, im Convers und bei den Zielen nach und nennt den
  Digipeater, an dem die Station ist, oder wann sie zuletzt gehört wurde. Eine leere Zeile bricht die
  Suche ab, `SETSEARCH` zeigt die Suchwege. Suchrufe anderer Knoten gehen weiter.
- PaxNet: `PARMS` und `MODE` zeigen den ganzen Namen eines Ports, `VERSION` auch das System. Benutzer
  ohne Verkehr werden nur noch getrennt, wenn eine Zeit eingestellt ist.
- PaxNet: Nach einem Neustart gehen die Verbindungen auch dann weiter, wenn ein Gerät entfernt oder
  hinzugefügt wurde. Ein AXUDP-Gerät mit neuem Namen erkennen die Einstellungen von PaxNet wieder.
- Convers: Persönlicher Text, Breite und Zeichensatz der Besucher bleiben dauerhaft gespeichert. Nach
  einem Update werden die Links zu anderen Servern neu aufgebaut, damit die Partner die neue Version
  sehen.
- Eine Station kann eine eigene Sprache für die Texte haben, die Paxon ihr sendet (Extras ›
  Stationen).
- Die Fenster der Einstellungen und von PaxNet merken sich ihre Größe, das von PaxNet lässt sich
  vergrößern.
- `paxon-core --setup-core` fragt ab, wie Fenster auf anderen Rechnern den Core erreichen, im eigenen
  Netz oder über ein Relay, und richtet den Dienst ein. `--version` nennt das System.
- Einstellungen › Erweitert › Experimente schaltet Funktionen ein, die noch erprobt werden. Die erste:
  Ein Funkkanal wird an das Paxon auf einem anderen Rechner verliehen. An echten Funkgeräten noch
  nicht erprobt.
- Portugiesisch: die Wörter der Funkamateure in Portugal, im Programm und im Handbuch.

## Paxon NT 4.0.4059 (Build 4059, 2026-12-26)

Änderungen seit 4.0.4058.

- PaxNet listet Links und Ports nach Portnummer auf: `LINKS`, `PARMS` und Ansicht › PaxNet-Status,
  gleich wie sie in den Einstellungen stehen.
- PaxNet, Sysop: Ein Nachbar wird so entfernt, wie er eingetragen wird, `L - 2 DB0ABC`, und
  `RESET 2 DB0ABC` baut den Link neu auf. Mit Doppelpunkt, `2:DB0ABC`, gehen alle drei ebenso.

## Paxon NT 4.0.4058 (Build 4058, 2026-12-26)

Änderungen seit 4.0.4057.

- Neues Gerät AXUDP-Userzugang: Benutzer erreichen PaxNet über Internet oder HAMNET von beliebigen
  Adressen, ohne dass der Sysop sie einträgt. Paxon merkt sich zu jedem Rufzeichen, von wo es
  zuletzt gesendet hat. AXUDP-Geräte mit fester Gegenstation können denselben UDP-Port benutzen.
  Frames zwischen den Benutzern gehen auf Wunsch auch direkt. Rufzeichen werden nicht geprüft. Noch
  nicht mit Benutzern aus dem Internet erprobt.
- Jedes Gerät kann eine Bezeichnung bekommen, wie bisher schon AXUDP. Sie steht in der Geräteliste
  hinter dem Status und im Dialog „Verbinden“ beim Funkkanal.
- Das Handbuch gibt es jetzt in allen sieben Sprachen. Info › Handbuch öffnet es, F1 in einem
  Dialog die passende Seite, und Fehler beim Start bieten die Seite dazu an.
- IPKISS ist mit einem TNC4E erprobt, SRP mit TNC2 und TNC3S.
- Mehrere Geräte an einem seriellen Port: Ein neues übernimmt Baudrate und Handshake der anderen
  und die nächste freie Nummer; eine Änderung gilt für alle. Bisher wurde das zweite Gerät mit
  abweichender Baudrate abgewiesen.
- Verbindung › Bake öffnet immer die Liste der Baken, auch wenn sie leer ist.
- Französische, spanische, italienische, portugiesische und niederländische Texte überarbeitet:
  einheitliche Begriffe und Anrede.
- Leerzeichen am Ende einer vollen Zeile verschieben umbrochenen Text nicht mehr zur Seite.
- Registerkarten sind bei jeder Bildschirmskalierung so breit wie ihre Beschriftung.

## Paxon NT 4.0.4057 (Build 4057, 2026-12-26)

Änderungen seit 4.0.4056.

- Andere Programme, etwa für APRS, benutzen die Funkkanäle von Paxon neben Paxon: ein KISS-Server
  über TCP und ein AGWPE-Server, eingeschaltet unter „Von anderen Rechnern erreichbar“, nur für
  diesen Rechner oder für das lokale Netz. Über AGWPE lesen Programme auch den Monitor mit, bauen
  Verbindungen auf und werden gerufen, unter eigenen Rufzeichen. Ein Passwort kennt keines der
  beiden Protokolle; „Nur diese Adressen“ nennt die Rechner, die einen Server benutzen dürfen. Über
  Hostmode-TNCs und FlexNet gehen Verbindungen und UI-Frames mit Text. Noch nicht mit echten
  Programmen erprobt.
- Es gibt jetzt ein Handbuch, auf Deutsch und Englisch: <https://paxon.app/handbuch/>
- Die Baken von PaxNet und die von Verbindung › Bake sind eine Liste, in der jede ein- und
  ausgeschaltet und geändert wird. Eine Bake kann nach einem Neustart weiterlaufen, und ihr Text
  kann Uhrzeit, Datum, Version und die erste Zeile einer Datei enthalten. Die Seite „Baken“ der
  PaxNet-Einstellungen entfällt, ihre Baken werden übernommen.
- PaxNet auf einem Raspberry Pi oder einem Server ohne Desktop: `paxon-core --setup-paxnet` richtet
  es mit Fragen ein, `--edit` ändert die Einstellungen und prüft sie dabei, `--check` findet Fehler
  darin, `--status` zeigt Ports, Nachbarn und Besucher, `--node` öffnet den Prompt, `--list-devices`
  nennt die seriellen Ports, Modems und Soundkarten. `PAXNET.de.md` führt vom Paket bis zum
  laufenden Knoten, und die Linux-Pakete haben eine man-Page.
- Neues Gerät IPKISS: ein TNC4e im Netzwerk, ein Gerät für jeden seiner Funkports, über AXUDP oder
  AXIP. Noch mit keinem echten TNC erprobt.
- Soundmodem: „Kalibrieren“ sendet eine Minute lang Mark-, Space- oder Wechselton, bei 9600 Baud
  auch einen Bitfehlertest, dessen Fehler die Seite „Empfang“ einer anderen Station mit Paxon NT
  zählt.
- Einstellungen › Geräte hat einen Knopf, der das Kalibrieren startet und stoppt, anstelle des
  Kontextmenüs der Liste.
- Baken und andere UI-Frames, die eine Minute auf einen freien Kanal gewartet haben, werden nicht
  mehr gesendet (Soundmodem, AATiS, 6PACK, PR430).
- AXUDP liest auch Datagramme der Version 2; die Liste der gehörten Stationen zeigt den Pegel und
  die Güte, die sie nennen.
- Der Monitor und „Verbindung mitlesen“ zeigen die Meldungen von FlexNet-Knoten in Worten, ihre
  Ziele in Spalten.
- PaxNet nennt seinen Nachbarn die höchste SSID seiner Einstellungen, auch wenn Paxon sie als
  eigenes Rufzeichen hat.
- Ein Systemdienst, dessen Einstellungsdatei sich nicht lesen lässt, endet und lässt die Datei, wie
  sie ist, statt ohne Geräte weiterzulaufen.
- Dialoge: Steuerelemente auf gemeinsamen Linien, schmalere Bildlaufleisten, kleinere Pfeile in
  Kombinationsfeldern, Panels mit einfachem Rahmen und mehr Platz neben dem Text von Knöpfen. Das
  Fokusrechteck erscheint nur, solange die Tastatur benutzt wird.

## Paxon NT 4.0.4056 (Build 4056, 2026-12-26)

Änderungen seit 4.0.4055.

- PaxNet behält seine Verbindungen über einen kurzen Neustart (bis zu 15 Minuten), etwa bei einem
  Update: Besucher, Nachbarn, Circuits und der Convers machen dort weiter, wo sie waren.
  Convers-Partner über TCP werden neu gerufen. Das beendete Programm muss das schon können, es wirkt
  also ab dem Update nach diesem.
- Neues Gerät AXIP: AX.25 direkt in IP-Paketen (Protokoll 93), ohne UDP, für Knoten, die es noch
  sprechen. Es braucht besondere Rechte: Administratorrechte unter Windows, `CAP_NET_RAW` unter
  Linux, root unter macOS (siehe README). Noch nicht mit anderen Programmen erprobt.
- Neues Gerät SRP, das Serial Ring Protocol, dessen Master bei (X)NET SRPM heißt: mehrere TNCs im
  Ring an einer seriellen Schnittstelle, mit bis zu 16 Funkports. Noch mit keinem echten TNC
  erprobt.
- PaxNet: Jede Eingabe während „link setup...“ bricht den Verbindungsaufbau ab, nicht nur eine
  leere Zeile, wie bei FlexNet und (X)NET.
- PaxNet hat ein Icon und, solange es eingerichtet ist, einen Knopf in der Befehlsleiste, der seine
  Einstellungen öffnet.
- Convers: Eine Station mit mehreren Anmeldungen steht nur einmal in den Listen, jeder Kanal einmal,
  mit ihrer ältesten Anmeldung.
- Convers: Vor einem Partner darf der Port auch mit Leerzeichen stehen, wie bei einem Nachbarn
  (`4 DB0ABC-5`); eine solche Zeile wurde nie verbunden.
- Die Einstellungen von PaxNet nennen die Syntax von Nachbarn, Convers-Partnern, Baken und
  Sperrliste unter dem Feld statt in seiner Beschriftung.
- Felder, Listen, Auswahlfelder und Knöpfe haben Rahmen in einem Grau, Gruppenfelder und Register in
  einem anderen, besser zu sehen als bisher; die Registerseiten sehen rechts und unten nicht mehr
  aus, als hätten sie einen zweiten Rahmen.
- Linux: Das AppImage startet auch auf Systemen ohne `libxkbcommon-x11` und ähnliche Bibliotheken.

## Paxon NT 4.0.4055 (Build 4055, 2026-12-25)

Änderungen seit 4.0.4054.

- Ein Fenster an einem Core auf einem anderen Rechner hat von Anfang an so viele Kanäle wie dieser
  Core. Es blieb bei der Zahl, die am eigenen Rechner eingestellt ist, und konnte so bei zehn
  Kanälen neun zeigen und bei neun acht. Das gilt auch für die Zahl der Zeilen, die die Konsolen
  behalten.

## Paxon NT 4.0.4054 (Build 4054, 2026-12-25)

Änderungen seit 4.0.4053.

- macOS: In den Dialogen zum Öffnen (Datei senden, Klänge, Sicherung einspielen) lassen sich wieder
  Dateien wählen; sie waren alle ausgegraut. „Alle Dateien“ wirkt auch beim Speichern.
- Der Sendedialog nimmt Dateien an, die auf ihm abgelegt werden, auf allen Systemen.
- Ansicht › Link-Inspektor öffnet für jeden Kanal ein eigenes Fenster, das bei seinem Kanal
  bleibt, wenn ein anderer der aktive wird; so lassen sich mehrere Links zugleich beobachten.
- PaxNet begrüßt mit Namen und Version, „PaxNet 4.0.4054“, und deine Begrüßung folgt in derselben
  Zeile. Das Rufzeichen steht nicht mehr darin: Soll es erscheinen, schreib es in die Begrüßung
  (Extras › PaxNet › Texte).
- PaxNet: Ein Sysop trägt Partner des Convers auch im Convers selbst ein: `/links DB0XYZ` nimmt
  einen auf, `/links - DB0XYZ` nimmt ihn heraus.
- PaxNet: `C -12` am Prompt verbindet mit dem Rufzeichen des Knotens mit dieser SSID, wie bei
  FlexNet.
- PaxNet ist auf Funk gelaufen, mit Links zu FlexNet und (X)NET.
- Die Dialoge der Geräte an einer seriellen Schnittstelle (KISS, 6PACK, PR430, Hostmode, die PTT
  des Soundmodems) zeigen eine Schnittstelle, sobald sie eingesteckt ist. Die PTT des Soundmodems
  bietet die Schnittstellen des Rechners an, auf dem der Core läuft.

## Paxon NT 4.0.4053 (Build 4053, 2026-12-25)

Änderungen seit 4.0.4052.

- PaxNet hat einen Convers, eine Konferenz in Kanälen mit dem Protokoll von ppconvers: `CONVERS
  [Kanal]` am Prompt führt hinein, `/help` nennt seine Befehle, `/quit` führt zurück. Partner aus
  Extras › PaxNet › Convers verbinden ihn mit denen anderer Knoten, über Funk oder über TCP im
  Internet; jede Seite trägt die andere ein. Ausprobiert mit conversd-saupp und (X)NET, noch nicht
  auf Funk.
- PaxNet: Der Sysop sieht und ändert alle Einstellungen außer dem Passwort am Prompt, über Funk,
  mit den Befehlen von FlexNet (`MY`, `L`, `P`, `MODE`, `WRITE`; `H` nennt sie). Was ihn aussperren
  könnte, gilt nur 10 Minuten, wenn er es nicht über eine neue Verbindung mit `OK` behält.
- PaxNet: Eine seiner SSIDs kann eine Station auf einem Port sein, etwa eine Mailbox (Nachbar
  `2 DB0XYZ-8 LOCAL`): Ein Connect auf DB0XYZ-8 erreicht von überall die Mailbox und, solange sie
  nicht antwortet, PaxNet selbst.
- PaxNet: `L` zeigt die Linkzeit zu einem (X)NET-Nachbarn sofort, nicht erst nach einigen Minuten.
- PaxNet: Eine geänderte Portnummer erscheint am Prompt (`P`), ohne Paxon neu zu starten.
- Die Meldung „Kein Kanal für UI-Pakete ausgewählt.“ kommt nicht mehr, obwohl ein Ziel gesetzt
  ist.
- Das Update installiert die Version, die beim Ja die neueste ist, auch wenn sie erschienen ist,
  während die Frage offen war.
- Ansicht › PaxNet heißt jetzt PaxNet-Status, und in Extras › PaxNet steht „PaxNet einschalten“.
- Dialoge: mehr Abstand zwischen Kontrollkästchen, und Texte, die bei manchen Bildschirmskalierungen
  abgeschnitten waren, passen.

## Paxon NT 4.0.4052 (Build 4052, 2026-12-25)

Änderungen seit 4.0.4051.

- PaxNet: Ein Connect auf eine höhere SSID eines FlexNet-Nachbarn oder über sie (etwa DB0ABC-1 des
  Nachbarn DB0ABC) funktioniert. PaxNet setzte das Rufzeichen des Nachbarn zusätzlich in den Pfad,
  und (X)NET schickt einen solchen Connect zurück.
- PaxNet: Die Ports haben frei wählbare Nummern (Extras › PaxNet › Kanäle), dieselben in PaxNet
  und, solange es läuft, im Monitor. Nachbarn, Baken und die anderen Zeilen, die einen Port nennen,
  folgen einer Änderung.
- PaxNet: Ein Kanal kann nur für PaxNet da sein, nicht für Paxon. Er wird für eigene Connects und
  Baken nicht mehr angeboten, und deine Rufzeichen nehmen dort keine direkten Connects an.
- Solange PaxNet eingeschaltet ist, läuft Paxon nach dem Schließen des letzten Fensters weiter,
  damit die Links zu den Nachbarn bestehen bleiben.
- PaxNet ist aus, bis du es unter Extras › PaxNet einschaltest.
- PaxNet: Eine direkt gehörte Station bleibt erreichbar, wenn ein Digipeater ihre Frames
  wiederholt.
- DAMA: Ein Disconnect wartet auf den Poll des Masters, wie spät er auch kommt.
- Die Statuszeile zeigt nicht mehr, von welchem Rechner ein anderes Fenster gesendet hat.

## Paxon NT 4.0.4051 (Build 4051, 2026-12-25)

Änderungen seit 4.0.4050.

- PaxNet, ein Knoten (Digipeater) in Paxon, mit eigenem Rufzeichen: Extras › PaxNet richtet ihn
  ein und schaltet ihn ein. Stationen verbinden sich mit ihm oder durch ihn hindurch, auch von
  einem Funkkanal auf einen anderen; an seinem Prompt verbinden sie sich weiter und fragen nach
  gehörten Stationen, Benutzern und deinen Texten. Er sendet Baken, sperrt Stationen und lässt
  einen Sysop sich von außen anmelden. Noch nicht auf Funk ausprobiert.
- PaxNet verbindet sich mit anderen Knoten über FlexNet und NET/ROM (mit INP3), sodass ferne Ziele
  allein mit ihrem Rufzeichen erreichbar sind. Ausprobiert über AXUDP mit (X)NET 1.39, LinBPQ und
  FlexNet32.
- PaxNet kann auf einem Kanal DAMA-Master sein (noch nicht mit einem echten TNC ausprobiert), und
  Kanäle an einem Sender wechseln sich ab.
- Ansicht › PaxNet zeigt die Nachbarn, Ziele und Verbindungen des Knotens; du selbst besuchst ihn
  über den Kanal „PaxNet“ im Connect-Dialog.
- AXUDP: Mehrere Geräte können denselben lokalen UDP-Port benutzen, eines für jeden Partner.
- AXUDP: Eigene Connects benutzen jetzt AX.25 2.0: Mit dem Angebot von 2.2 dauerte ein Connect
  durch einen FlexNet-Knoten Sekunden länger. Von Stationen, die 2.2 anbieten, wird es weiterhin
  angenommen; in den Parametern des Ports lässt sich das Angebot wieder einschalten.

## Paxon NT 4.0.4050 (Build 4050, 2026-12-24)

Änderungen seit 4.0.4049.

- Windows: Mehrere lange Frames auf einmal erreichen einen TNC oder Transceiver mit eigenem
  USB-Anschluss nur noch einmal. Das Quansheng UV-K5 mit der 6PACK-Firmware bekam sie ab drei
  Frames mit 256 Bytes bis zu zehn Sekunden lang immer wieder und sendete sie ebenso oft; danach
  fiel der Port aus.
- PR430: Ein neues Gerät beginnt mit einem TXDELAY von 60 ms; eingerichtete Geräte behalten
  ihres.

## Paxon NT 4.0.4049 (Build 4049, 2026-12-24)

Änderungen seit 4.0.4048.

- YAPP: Dateien lassen sich damit senden und empfangen, auch mit Prüfsummen (YappC). Eine
  abgebrochene Datei geht dort weiter, wo sie aufgehört hat, wenn die Gegenstation das kann.
- Dateien senden: Der Dialog sagt, wie lange die Dateien brauchen, verkleinert Bilder mit
  Vorschau, nimmt ein Bild aus der Zwischenablage und sendet Dateien als ZIP, wo sie dadurch
  kleiner werden.
- 7Plus: Kommt zu einer gesendeten Datei eine `.err`-Datei zurück, schreibt Paxon die
  Korrekturdatei und fragt, ob es sie senden soll. Noch nicht mit dem originalen 7PLUS
  ausprobiert.
- Verbindung › Bake sendet einen Text als UI-Paket, einmal oder alle 1 bis 1440 Minuten, auch als
  APRS-Position aus einem Locator oder Koordinaten. Eine Bake, die wiederholt wird, ist in der
  Menüzeile zu sehen; sie beginnt nie von selbst wieder.
- Datei › Sicherung legt Einstellungen, Stationsdatenbank, Klänge und PGP-Schlüssel in eine
  ZIP-Datei, Passwörter und Schlüssel nur verschlüsselt, und spielt sie wieder ein, auch auf
  einem anderen Rechner. Dort gibt es auch ein Diagnosepaket ohne Passwörter und Schlüssel.
- Benachrichtigungen des Systems, solange Paxon nicht vorn ist: Eine Station verbindet sich oder
  klingelt, auf Wunsch auch empfangener Text, Trennungen und Dateiübertragungen (Einstellungen ›
  Klänge).
- Kompression des Textes einer Verbindung wie bei TNT und LinPac: `//COMP ON` und `//COMP OFF`.
- Neue Fernsteuerbefehle `//time`, `//uptime` und `//activity` (wie lange deine letzte Eingabe her
  ist; aus, bis du es erlaubst) und eine eigene Begrüßung, solange kein Fenster mit dem Core
  verbunden ist (Einstellungen › Texte, „Begrüßung (abwesend)“).
- Soundmodem: PTT über CI-V für Icom-Transceiver, sodass ein IC-705 nur sein USB-Kabel braucht.
  Der linke oder rechte Kanal der Soundkarte lässt sich wählen, und mehrere Modems können sich
  eine Karte teilen: zwei Funkgeräte oder 1200 und 9600 Baud gleichzeitig an einem. Beides ist
  noch nicht mit echten Funkgeräten ausprobiert.
- Monitor: APRS zeigt die Nachkommastellen aus `!DAO!`, Status und Gerät von Mic-E-Stationen,
  Leistung, Antenne und Reichweite, Telemetrie und die Sätze von GPS-Empfängern.
- BPQ-Knoten werden an ihrem Prompt erkannt und ihr Chat (BPQChatServer) als Convers, mit dem Echo
  so, wie der Server schreibt.
- Das Fenster „Gerätestatus“ ist weg: Das Symbol der Geräte in der Menüzeile öffnet Einstellungen
  › Geräte, auch ohne ein Gerät. Die Geräteliste dort zeigt, wie die Soundmodems empfangen, und
  ihr Kontextmenü kalibriert einen 6PACK-TNC oder ein PR430. Ein hinzugefügtes Gerät zeigt gleich
  seine Einstellungen.
- Linux-Pakete (.deb, .rpm, Arch): Ab dieser Version installiert das Fenster neue Versionen
  selbst, nach der Frage nach dem Passwort (`pkexec`).
- Das Gerät Kernel-AX.25 (Linux) ist entfernt: Es war nie an einer echten Schnittstelle
  ausprobiert. Eines in den Einstellungen wird mit einer Meldung ausgelassen.

## Paxon NT 4.0.4048 (Build 4048, 2026-12-24)

Änderungen seit 4.0.4047.

- Gehörte Stationen: Ist der Monitor der aktive Kanal (F12), listet der Bereich darunter sie
  mit Uhrzeit, Funkkanal, Weg, Zahl der Frames und beim Soundmodem Pegel und Güte des letzten.
  Ein Doppelklick öffnet den Verbinden-Dialog. Andere Stationen bekommen die letzten zehn mit
  `//mheard`.
- Ansicht › Verbindung mitlesen (auch im Kontextmenü des Monitors) liest eine Verbindung anderer
  mit: den Text beider Stationen in der richtigen Reihenfolge, wiederholte Frames nur einmal,
  fehlende gekennzeichnet.
- Monitor: Er nennt andere Protokolle beim Namen (NET/ROM, FlexNet, IP, ...) und zeigt als
  lesbare Zeilen, was NET/ROM- und FlexNet-Knoten einander melden. Ein Filter (Einstellungen ›
  Monitor) zeigt nur die Frames bestimmter Rufzeichen oder eines Funkkanals. Datei › Monitor
  aufzeichnen schreibt die Frames aller Funkkanäle in eine Datei für Wireshark (pcapng). Text in
  UTF-8 erscheint nicht mehr als BIN.
- Neues Gerät AGWPE: die AGW Packet Engine oder ein anderes Programm mit ihrer
  TCP-Schnittstelle. Darüber gehen nur rohe Frames, Layer 2 bleibt in Paxon NT. Noch nicht an
  einem echten Server ausprobiert.
- KISS-TNCs: Eine Prüfsumme auf der seriellen Leitung lässt sich wählen (SMACK oder die von RMNC
  und FlexNet). Die Seite „KISS-Modus“ schaltet einen TNC in KISS und zurück, mit Vorlagen für
  einen TNC2 und für Kenwood TH-D72, TM-D710, TH-D74 und TH-D75 (mit den Funkgeräten bisher
  ungetestet).
- Soundmodem: Die Seite „Empfang“ seiner Einstellungen zeigt den Aufnahmepegel, ob der Kanal
  belegt ist, und die empfangenen, korrigierten und beschädigten Frames. Kurze FX.25-Blöcke sind
  aufgebaut wie bei Dire Wolf, sodass beide die des anderen korrigieren; Paxon NT bis 4.0.4047
  kann die dieser Version nicht korrigieren.
- Weniger unnötige Wiederholungen mit Soundmodem, AATiS, 6PACK und PR430: Der Timer ruht, solange
  Frames auf einen freien Kanal warten, und von mehreren wartenden Quittungen geht nur die letzte
  hinaus. Ein zweites Final lässt nicht mehr den ganzen Burst noch einmal senden.
- Eine Soundkarte, die ohne Fehlermeldung stehen bleibt, hält den Sender nicht mehr getastet.
  Frames, die vor dem Schließen eines Geräts übergeben wurden, etwa der Disconnect, gehen noch
  hinaus.
- Fehlt beim Start ein Port, die PTT oder ein USB-Modem, oder nimmt ein TNC nichts an, wird es
  alle 5 Sekunden wieder versucht, statt das Gerät zu beenden.
- Passwörter: Eine andere Station konnte an gespeicherte Passwörter anderer kommen, indem sie das
  Programm mit `//echo` eine Login-Zeile senden ließ. Jetzt macht nur eine Zeile, die du selbst
  eingibst, den Weg für eines frei.
- Fernsteuerbefehle: Text eines anderen Programms, etwa seine Hilfe, gilt nicht mehr als Befehl,
  beantwortet werden höchstens 20 in der Minute, und Stationen, die ihre Zeilen mit CR LF beenden,
  werden verstanden.
- Auch die Nachrichtenlisten von BPQMail und FBB werden erkannt, und markierte Nachrichten werden
  über ihre Nummern gelesen und gelöscht.
- Dateiübertragung: viele Korrekturen für AutoBIN, DIDADIT (unter anderem mit OpenBCM) und 7Plus.
  Der Rest einer abgebrochenen Datei erscheint nicht mehr als Text, eine Datei gilt als gesendet,
  sobald sie ganz quittiert ist, und Teile zweier Versionen einer 7Plus-Datei werden
  auseinandergehalten.
- Ein Anrufer wird nicht mehr wegen einzelner Wörter in seiner ersten Zeile für eine Mailbox,
  einen Knoten oder ein Convers gehalten.
- APRS: Schneefall, Reply-Acks und der Wind komprimierter Wetterberichte werden angezeigt.
- AXUDP: Die Geräteliste sagt, wenn Datagramme der Gegenstation wegen einer falschen Prüfsumme
  verworfen werden.
- Windows-Setup: Es beendet ein laufendes Paxon und seinen Core selbst, behält Einstellungen und
  Verbindungen und startet beide danach wieder. Der Text der Sprachauswahl ist nicht mehr
  abgeschnitten.
- Bei mehreren Fenstern an einem Core erfährt ein Fenster immer, dass der Core beendet ist.

## Paxon NT 4.0.4047 (Build 4047, 2026-12-22)

Änderungen seit 4.0.4046.

- Die Zahl der Kanäle stimmt auch bei mehreren Fenstern an einem Core. Ein Fenster konnte bei 10
  eingestellten Kanälen weiter 8 zeigen, was man auch eingab, und eine Änderung konnte abgelehnt
  werden, weil ein anderes Fenster die neue Zahl des Cores als eigene Änderung zurückgab.
- Das Fenster „Gerätestatus“ lässt sich verbreitern: Die Spalte mit dem Status wächst mit, und das
  Fenster behält seine Größe.
- Monitor: Die über seine Eingabezeile gesendeten Zeilen (UI-Frames, etwa eine Bake) bleiben über
  einen Neustart dort stehen, die letzten 20.
- Debian- und Ubuntu-Pakete: apt entfernt `paxon` nicht mehr, wenn nur `paxon-core` aktualisiert
  wird. Ist 4.0.4046 oder älter installiert, gilt die alte Regel noch ein letztes Mal: beide
  Pakete dieser Version in einem Befehl installieren.
- Das Protokoll des Cores nennt die Einstellungen, die er von einem Fenster übernimmt, mit
  Kanälen und Zeilen.

## Paxon NT 4.0.4046 (Build 4046, 2026-12-22)

Änderungen seit 4.0.4045.

- PR430: Das Quansheng UV-K5 V3 mit seiner 6PACK-Firmware arbeitet als dieses Gerät, auch auf 2 m
  (144 bis 146 MHz); die dort übliche Ablage von 0,6 MHz lässt sich wählen.
- Windows: „Von anderen Rechnern erreichbar“ öffnet sich sofort. Bis der Dialog kam, stand Paxon
  still, wegen einer Konsole, die Windows unsichtbar öffnete (länger mit Windows Terminal als
  Standardterminal).

## Paxon NT 4.0.4045 (Build 4045, 2026-12-22)

Änderungen seit 4.0.4044.

- Windows: Das Update läuft nicht mehr ins Leere, während ein Core dieses Rechners im Hintergrund
  weiterläuft (Betrieb ohne Fenster, oder das Fenster arbeitet mit einem Core auf einem anderen
  Rechner): Dieser Core endet, behält seine Verbindungen und läuft nach dem Update wieder. Das
  Setup fordert ihn auch dann dazu auf, wenn eine frühere Version das Update startet. Läuft Paxon
  nach einer Minute noch irgendwo, sagt das Setup das und startet Paxon wieder, statt wortlos zu
  enden.
- Der Core braucht bei vielen Kanälen und Konsolenzeilen weniger Speicher (40 Kanäle mit je 10.000
  Zeilen und einem verbundenen Fenster: 101 statt 217 MB unter Linux). Ein Fenster holt den Text
  der Konsolen für je zwei Kanäle auf einmal, den des aktiven Kanals zuerst.
- Wechsel zu einem Core mit mehr Kanälen als beim vorigen: Der Text der zusätzlichen Kanäle
  erscheint, sie blieben leer. Die Konsolen zeigen nicht mehr den Text des vorigen Cores, bis der
  des neuen da ist.

## Paxon NT 4.0.4044 (Build 4044, 2026-12-22)

Änderungen seit 4.0.4043.

- Einstellungen eines Cores auf einem anderen Rechner: OK startet seine Geräte nicht mehr neu,
  nachdem die Seite „Geräte“ offen war; das beendete ihre Verbindungen. Das Fenster hatte Geräte,
  die es noch nicht kannte, für nicht bereit gehalten; dasselbe konnte geschehen, nachdem ein
  anderes Fenster ein Gerät hinzugefügt hatte.
- Einstellungen › Dateien bei einem Core auf einem anderen Rechner: Gezeigt werden die Ordner auf
  dem Rechner des Cores, nicht mehr die auf diesem, und ein Ordner wird in der Schreibweise jenes
  Rechners angenommen (`/Users/...`, eingegeben in einem Fenster unter Windows). Die geltenden
  Ordner erscheinen, sobald auch der Core diese Version hat; ein älterer lässt sie leer, wo seine
  Vorgaben gelten.
- Dateien auf einem Core auf einem anderen Rechner, beim Wählen eines Ordners für die
  Einstellungen: „Standardordner“ kehrt zur Vorgabe zurück, der Knopf zum Wählen eines Ordners
  zeigt seinen ganzen Text, und die Liste nennt den Ordner der empfangenen Dateien und den
  persönlichen Ordner. Der Knopf „Orte“ ist weg: „Übergeordneter Ordner“ führt von `/`
  oder einem Laufwerk aus dorthin.
- Core als Dienst: Hat sein Konto keinen Download-Ordner (Linux), landen empfangene Dateien im
  Ordner `received` in seinem Datenordner, nicht mehr neben seinen Einstellungen, und kein Ordner
  der Einstellungen darf der sein, in dem sie selbst liegen. Eine Station hätte dorthin eine Datei
  mit dem Namen der Schlüsseldatei der Clients senden können. Bisher empfangene Dateien bleiben,
  wo sie sind.
- `paxon-core --config` mit der Schlüsseldatei der Clients (`paxon-clients.toml`) sagt, welche
  Datei erwartet wird, statt die Schlüssel dorthin zu schreiben, wo kein Core sie liest.

## Paxon NT 4.0.4043 (Build 4043, 2026-12-21)

Änderungen seit 4.0.4042.

- Konsole: Ein Rechtsklick neben den markierten Text behält die Markierung, sodass „Kopieren“ im
  Kontextmenü sie noch findet; ohne Markierung setzt der Rechtsklick wie bisher die Schreibmarke.
- Tippen, während eine Konsole den Fokus hat, geht in die Eingabezeile, die den Fokus übernimmt;
  auf den Zeilen einer Mailbox-Liste markieren R, E und die Leertaste weiterhin die Nachrichten.
- Core ohne Fenster: Ein als root für den Dienst angelegter Schlüssel
  (`sudo paxon-core --config /var/lib/paxon/paxon.toml --add-client NAME`) bleibt für den Dienst
  lesbar; vorher meldete er „Der andere Rechner kennt diesen Schlüssel nicht“. Auch als root
  geschriebene Einstellungen behalten ihren Eigentümer.

## Paxon NT 4.0.4042 (Build 4042, 2026-12-21)

Änderungen seit 4.0.4041.

- macOS: Die Dateidialoge (einen Kanal in eine Textdatei sichern, einen Ordner wählen, Dateien
  senden) enden nicht mehr mit „Unerwarteter Fehler … another event is currently being handled“,
  wenn der Core etwas sendet, während sie offen sind.
- macOS: Abmelden, Neustart und Ausschalten behalten Platz und Größe des Fensters, die Bereiche
  und den Verlauf, wie es das Beenden tut.
- Portugiesisch: Ein Knoten heißt „Node“, wie die Funkamateure in Portugal sagen, statt „Nó“.

## Paxon NT 4.0.4041 (Build 4041, 2026-12-21)

Änderungen seit 4.0.4040.

- Neu: Linux auf 32-Bit-ARM (armv7), als `.deb` für Debian armhf ab Debian 13 / Raspberry Pi OS
  trixie und als `.tar.gz`.
- Von anderen Rechnern erreichbar › Betrieb ohne Fenster ist eine Wahl aus vieren: Paxon läuft
  nur, solange ein Fenster offen ist, nach dem Schließen weiter, bis du dich abmeldest, ab deiner
  Anmeldung (dein Dienst) oder ab dem Rechnerstart (der Dienst des Rechners). Die Seite zeigt, wie
  Paxon jetzt läuft und was jede Wahl bedeutet; OK oder Übernehmen richtet den gewählten Dienst
  ein und entfernt den vorigen.
- macOS: Beenden (⌘Q, das App-Menü oder das Dock) behält Platz und Größe des Fensters, die
  Bereiche und den Verlauf, wie das Schließen des Fensters; vorher öffnete sich Paxon im zuletzt
  gesicherten Zustand.
- Die Statuszeile zeigt vor den Linkfeldern das eigene Rufzeichen, die Gegenstation und deren
  Typ. Den Core zeigt sie nicht mehr (einen Wechsel meldet der Core-Umschalter, den Stand eines
  Downloads Datei › Dateien auf …), auch nicht die effektive Baudrate (die zeigt der
  Link-Inspektor); den Platz hat das Feld für die Datei.
- `*** starting convers` eines Knotens macht die Station zum Convers, der Prompt `=>` des Knotens
  macht sie wieder zum Knoten.
- Tabulatoren in mehrzeiligen Textfeldern reichen wie in Windows bis zum nächsten Tabstopp, und
  Zeilen werden nach ihnen umbrochen.
- Den Schieber einer Bildlaufleiste zu ziehen, der seine Bahn ganz ausfüllt, springt nicht mehr
  an den Anfang.
- Paxon Remote kann die Textbausteine der Funktionstasten senden; der Core bedient die App auch in
  der Protokollversion vor seiner eigenen.

## Paxon NT 4.0.4040 (Build 4040, 2026-12-21)

Änderungen seit 4.0.4039.

- „Von anderen Rechnern erreichbar“ (am rechten Ende der Menüzeile) wählt zwischen nur diesem
  Rechner und dem lokalen Netz, gilt sofort und zeigt die Adressen, unter denen andere Rechner
  Paxon erreichen; das Relay ist ein Kontrollkästchen. Zugelassene Rechner stehen mit ihrer
  letzten Verbindung in der Liste; „Rechner zulassen“ zeigt die Zugangszeile des neuen Rechners
  als QR-Code und als Text zum Kopieren. Der Name eines Schlüssels wird unabhängig von Groß- und
  Kleinschreibung gefunden.
- „Anderen Rechner hinzufügen“ übernimmt eine Zugangszeile aus der Zwischenablage und prüft mit OK
  die Verbindung: Ist der Rechner erreichbar, kommt er unter dem Namen, den er nennt, in die
  Liste, und Paxon wechselt zu ihm; ist er es nicht, sagt der Dialog, warum. Die einzelnen Felder
  stehen unter „Von Hand“. Verwalten › Zugang ändern gibt einem Rechner einen neuen Zugang, ohne
  ihn zu entfernen.
- Eine verlorene Verbindung zum anderen Rechner zeigt nach ein paar Sekunden ein Band über den
  Konsolen, mit „Jetzt versuchen“ und „Auf diesem Rechner arbeiten“; inzwischen getippte Zeilen
  bleiben in der Eingabezeile. Endet Paxon auf dem anderen Rechner, bleibt das Fenster offen und
  verbindet sich, sobald es wieder da ist.
- Nach einem Rechner, der beim Start nicht erreichbar ist, diesen Rechner nicht mehr kennt oder
  eine andere Version hat, wird immer gefragt; nie tritt stillschweigend das Paxon dieses Rechners
  an seine Stelle. Ein älteres lässt sich von hier aus aktualisieren, auch ohne Dienst.
- Der Hinweis des Core-Umschalters sagt, wie Paxon dort läuft (als Dienst, im Hintergrund oder mit
  dem Fenster), wie lange schon, wie viele Fenster damit arbeiten und wie andere es erreichen;
  dieser Rechner ist mit „(lokal)“ gekennzeichnet, und Rechnernamen sind klein geschrieben. Strg
  mit der Taste links neben der 1 öffnet den Core-Umschalter.
- Beim Schließen des Fensters mit bestehenden Verbindungen fragt Paxon, ob es im Hintergrund
  weiterläuft, sich beendet oder offen bleibt.
- Ein gescheiterter Start sagt, warum, und bietet Hilfe an: noch einmal versuchen, das Protokoll
  oder die Download-Seite öffnen oder dieses Programm auf die Version des anderen Rechners
  aktualisieren.
- Ein Core, dessen Adresse zum Lauschen noch nicht da ist, startet für diesen Rechner allein und
  versucht es weiter, statt nicht zu starten.
- Convers: Das lokale Echo zeigt den eigenen Text als `<Rufzeichen>: Text`, nach Wörtern
  umbrochen, wie der Server den der anderen zeigt; die Statuszeilen des Servers (`***`) kommen in
  der Farbe der Statusmeldungen, wie die lokalen Meldungen unter Einstellungen › Anzeige › Ausgabe
  jetzt heißen.
- Strg+0 stellt die Konsolenschrift auf 100 % zurück, statt Textbaustein 10 zu senden.
- Dialoge haben um ihre Steuerelemente das Grau des Hauptfensters und auf Registerseiten ein
  helleres Grau, mit gleichmäßigem Abstand um Beschriftungen, Steuerelemente, Rahmen und Knöpfe.
- Felder, die in Groß- oder Kleinbuchstaben umwandeln, behalten ß und die Ligaturen, wie Windows
  es tut.
- Der Relay-Dialog verweist auf die Datenschutzerklärung des öffentlichen Relays.

## Paxon NT 4.0.4039 (Build 4039, 2026-12-20)

Änderungen seit 4.0.4038.

- Das Fenster hat auf jedem System wieder den Rahmen des Systems, mit dem Symbol des Programms.
  Der Core-Umschalter (ein Rechnersymbol und der Kurzname des Cores, mit der Liste der Cores) und
  das Symbol der Geräte (ein Klick öffnet Ansicht › Gerätestatus) sitzen am rechten Ende der
  Menüzeile; die Statuszeile zeigt die Geräte nicht mehr.
- Der beim Beenden von Paxon aktive Kanal ist beim nächsten Start wieder aktiv.
- Linux unter X11: Das Hauptfenster wächst nicht mehr bei jedem Start um seinen Rahmen.
- Linux unter Wayland (GNOME): Ein Dialog fester Größe behält seine Größe; dem Farbdialog fehlten
  OK und Abbrechen, weil ihm die Höhe der Titelleiste verloren ging.
- Windows: Still ausgeführt (`/S`) warten Setup und Deinstallation bis zu eine Minute auf ein
  laufendes Paxon und enden dann mit Exitcode 2, statt eine Frage zu stellen, die niemand sieht.

## Paxon NT 4.0.4038 (Build 4038, 2026-12-20)

Änderungen seit 4.0.4034 (die Vorabversionen 4.0.4035 bis 4.0.4037 sind enthalten).

**Fenster und Core**

- Fenster und Core sind zwei Programme: Jedes Paket enthält neben dem Fenster `paxon` den Core
  `paxon-core` (Ports, Verbindungen, Übertragungen). Das Fenster startet den Core und spricht mit
  ihm über WebSockets; unter Linux gibt es die .deb-, .rpm- und Arch-Pakete als `paxon` und
  `paxon-core`, das sich ohne Desktop installieren lässt (z. B. auf einem Raspberry Pi). Unter
  Windows und macOS sind beide Programme kleine Starter einer gemeinsamen Bibliothek (Setup 5,8
  statt 7,6 MB).
- Die Titelleiste nennt den Core, mit dem das Fenster arbeitet (ein Rechnersymbol und sein
  Kurzname), und öffnet eine Liste der Cores: der dieses Rechners, die Favoriten auf anderen
  Rechnern, zu denen man wechseln kann, „Anderen Rechner hinzufügen“, „Von anderen Rechnern
  erreichbar“ und „Verwalten“ (umbenennen, umordnen, entfernen). Windows 7 und 8 zeigen die Liste
  als Datei › Core. Die Statuszeile zeigt die Geräte nur, wo das Fenster keine eigene Titelleiste
  hat.
- Anderen Rechner hinzufügen: ein Core auf einem anderen Rechner, angegeben mit seiner Zugangszeile
  (eingefügt oder aus einem Bild ihres QR-Codes gelesen) oder mit Adresse, Schlüsselname und
  Schlüssel, dazu ein Kurzname; mit OK wechselt das Fenster ohne Neustart zu ihm, und
  vorausgeschriebene Eingabezeilen bleiben je Core erhalten. Nennt eine Adresse keinen Port, gilt
  7040.
- Von anderen Rechnern erreichbar › Zugang: die Adresse, unter der andere Rechner den Core
  erreichen, ein Relay für einen Core hinter NAT (das öffentliche Relay `wss://relay.paxon.app` ist
  voreingestellt; zuerst wird die Adresse versucht, dann das Relay) und ein Schlüssel für jeden
  Client mit seiner Zugangszeile `paxon://connect?...` und dem QR-Code (ohne Fenster:
  `paxon-core --add-client <Name> --qr`). Schlüssel sind 25 Buchstaben und Ziffern in fünf
  Fünfergruppen.
- Von anderen Rechnern erreichbar › Betrieb ohne Fenster: der Core im Hintergrund nach dem
  Schließen des Fensters, weitere Fenster an demselben Core, der Core als Dienst und „Core
  beenden“. Der Dienst (Windows-Dienst oder Anmeldeaufgabe, systemd-Units, launchd-Agent; auch
  `paxon-core --install-service` und „Paxon Core als Dienst einrichten“ im Windows-Setup,
  `/SERVICE`) läuft für den Rechner oder für den Benutzer; ein Systemdienst übernimmt die
  Einstellungen, die Stationsdatenbank, die Journale und die Texte, und ein Fenster mit den
  Standardeinstellungen benutzt seinen Core, bevor es einen eigenen startet. macOS 13 und neuer
  zeigt ihn in den Systemeinstellungen › Allgemein › Anmeldeobjekte.
- Eine abgebrochene Verbindung zum Core geht dort weiter, wo sie war; zu einem Core, der weg war
  oder den sein Dienst aktualisiert oder neu gestartet hat, verbindet sich das Fenster wieder. Ein
  Core je Datenordner; ein Fenster beendet nur einen älteren Core seines Rechners und bittet um ein
  Update, wenn der Core neuer ist.
- Einem Core auf einem anderen Rechner, der älter ist als das Fenster, bietet die Liste der Cores
  ein Update auf die Version des Fensters an; der Core der Linux-Pakete und der Windows-Dienst
  installieren es über einen Helfer mit Administratorrechten, ein AppImage und die macOS-App
  ersetzen sich selbst.
- Dateien zwischen Rechnern: Eine Datei, die über einen Core auf einem anderen Rechner gesendet
  wird, wird zuerst dorthin hochgeladen; Datei › Dateien auf ‹Rechner› holt, was jener Core
  empfangen hat; die Ordner der Einstellungen werden auf dem Rechner des Cores gewählt, den die
  Einstellungen im Titel nennen.
- Einstellungen › Geräte bietet die Gerätearten und seriellen Ports des Systems an, auf dem der
  Core läuft (Kernel-AX.25 für einen Core unter Linux, FlexNet für einen unter Windows).
- Mehrere Fenster an einem Core: In einem Fenster geänderte Einstellungen und Stationen übernehmen
  die anderen; eine Änderung auf der Grundlage von Einstellungen, die ein anderes Fenster
  inzwischen geändert hat, wird mit dem Namen jenes Fensters abgelehnt. Bei Text, den ein anderes
  Fenster gesendet hat, nennt die Statuszeile dessen Rechner.
- Jedes Fenster kann neben der Sprache des Cores eine eigene haben (Extras › Sprache, auch für die
  Texte an Stationen); Zustände und Fehler erscheinen in der Sprache des Fensters.
- Die Einstellungen sind aufgeteilt in die des Cores (`paxon.toml`, `state.toml`) und die des
  Fensters (`client.toml`, `client.state.toml`); das erste Speichern verschiebt die Werte und
  behält die alte Datei als `paxon.toml.bak`.
- Sicherheit: Der Core sperrt eine Adresse nach gescheiterten Handshakes eine Zeit lang, ein neuer
  Schlüssel für den Namen eines Clients beendet die Sitzung mit dem alten, Uploads landen in einem
  Ordner je Verbindung, und Schlüssel werden nie an einen Client oder über Funk gesendet. Unter
  Windows hält der Systemdienst seine Daten in einem Ordner, den nur Administratoren ändern
  dürfen, und ein Update installiert ein Setup nur, wenn dessen Signatur vom Herausgeber des
  installierten Programms stammt.
- Ein als Dienst laufender Core schreibt Start, Ende, Fehler und abgelehnte Verbindungen in das
  Windows-Ereignisprotokoll und das Systemprotokoll von macOS. Ein Fenster, dessen Schlüssel der
  Core ablehnt, sagt das in der Titelleiste; ein Fenster, das keinen Core findet, nennt den Grund
  in einem eigenen Meldungsfenster.

**Aussehen**

- Eigene Titelleiste mit dem Programmsymbol, „Paxon NT“ und der Version; Windows 10 und 11 behalten
  die Andocklayouts und die Fensterknöpfe des Systems, macOS seine Ampelknöpfe, unter Linux ist
  der ganze Rahmen gezeichnet. Das Hauptfenster um die Konsolen ist hellgrau.
- Neue Bilder in der Befehlsleiste und den Menüs, auf den Kanalknöpfen, am Rand der Konsole
  („Verbunden“ und „Getrennt“ als grüne und rote Lampe), in der Stationsliste, beim Gerätestatus und
  auf den Knöpfen, bei jeder Anzeigeskalierung scharf gezeichnet.
- Die Dialoge zum Verbinden und zum Senden von Dateien zeigen keine Bilder mehr und sind um deren
  Platz kleiner. Stationen: Die Kopfzeile hat Platz für ihren Text, und die Kontrollkästchen
  „Firewall“ und „Eigener Klang“ sitzen auf der Rahmenlinie ihrer Gruppe.
- Linux unter X11 ohne `Xft.dpi`: Das Fenster wird wie GTK- und Qt-Programme mit 100 % gezeichnet,
  auf Laptops mit kleinem, feinem Bildschirm nicht mehr mit 200 %; `paxon.log` nennt die Skalierung
  und woher sie stammt.
- Strg+Tab wechselt die Seiten des äußersten Registers, auch von einer Seite mit eigenen Registern
  aus; die Einstellungsseiten folgen einem breiteren Dialog. Ein hinter einem anderen geöffnetes
  Fenster beginnt ohne den Fokus. Ein langes Wort in einem umbrochenen Text (ein Pfad) wird
  getrennt, wo die Zeile voll ist.

**Packet Radio**

- Der Sende-Assistent sendet Dateien auch mit 7Plus und GoText; große Dateien werden in Teile
  zerlegt und die Stationsdatenbank geschrieben, ohne den Core aufzuhalten.
- „connected to“ ändert den Weg nur nach „***“ oder dem Prompt eines Knotens, nicht in einem
  Hilfetext.
- Windows: Serielle Ports für KISS, 6PACK und PR430 halten einen zu sendenden Frame nicht mehr bis
  zu 100 ms zurück, während der Port gelesen wird.
- Ein Gerät, das seine Threads nicht starten kann, meldet einen Fehler an seinem Port, statt den
  Core zu beenden; ein Soundmodem, das die Freigabe seiner PTT nicht starten kann, öffnet sich
  nicht, statt den Sender getastet zu lassen.
- Journalzeilen werden bei 4096 Bytes umbrochen, und ein beschädigter Journalplatz verliert nur
  seine Zeile.
- Stationsdatenbank: Einträge, deren Schlüssel kein gültiges Rufzeichen ist, werden beim Laden
  weggelassen und gemeldet, die Datei bleibt erhalten; eine beschädigte Delphi-Datenbank wird
  gemeldet, statt als leere importiert zu werden. Jedes Fenster erfährt, dass der Core sie nicht
  prüfen konnte.
- Ein Feld in Großschreibung nimmt an seiner Längengrenze einen Buchstaben, dessen Großform länger
  ist (ß → SS), ganz oder gar nicht an.

**Releases**

- Jede Datei eines Releases hat GitHubs Herkunftsnachweis (Build Provenance Attestation,
  `gh attestation verify <Datei> --repo udvlp/Paxon-NT`).
- Das Relay `paxon-relay` hat eine eigene Version und eigene Releases (Tags `relay-v…`), um es
  selbst zu betreiben: ein Linux-Archiv mit seiner systemd-Unit; ein Browser bekommt unter / eine
  Seite mit der Version.
- `paxon --version` und `paxon-core --version` nennen die Version mit ihrem Build.

## Paxon NT 4.0.4034 (Build 4034, 2026-12-18)

- Zurück von einem Knoten auf dem Weg („*** reconnected to“) wird eine Passwortabfrage dieses
  Knotens auch beantwortet, wenn diese Zeile den Knoten mit einer anderen oder ohne SSID nennt.
- Im Inneren rücken das Fenster und der Core (Ports, Verbindungen, Übertragungen) auseinander, als
  Schritt dahin, sie als eigene Programme laufen zu lassen:
  - Der Core baut die Geräte der Ports und die Übertragungen der zu sendenden Dateien.
  - Das Fenster hält seine eigene Kopie der Stationsdatenbank; die Datenbank gehört dem Core, er
    schreibt sie nach jeder Änderung und meldet, wenn das Schreiben scheitert.
  - Die Einstellungen der Übertragungen, der Fernsteuerbefehle und der Texte gehen an den Core.
  - Der Core sucht die seriellen Ports, Modems, Soundkarten und AX.25-Interfaces, die die
    Gerätedialoge auflisten.
  - Der Core führt die Liste der Verbindungen für den Fernsteuerbefehl //cstatus.

## Paxon NT 4.0.4033 (Build 4033, 2026-12-18)

- Die Statuszeile zeigt den Stationstyp der aktiven Verbindung (Digi, Mailbox, Convers, Terminal,
  Cluster), wie erkannt oder wie in der Stationsdatenbank eingestellt.
- Soundmodem unter macOS: Paxon NT fragt nach dem Zugriff auf das Mikrofon und darf aufnehmen; ohne
  Aufnahmegerät sagt das Soundmodem das.
- Einstellungen › Geräte › Soundmodem listet unter Linux jede Soundkarte einmal statt einmal für
  jedes ihrer ALSA-Geräte.
- Eine Passwortabfrage, die ohne Zeilenende auf den Prompt eines Knotens folgt (RMNC, FlexNet), wird
  beantwortet.
- Mehrzeilige Textfelder: Die Bildlaufleisten funktionieren, und der Text wird neben ihnen
  umbrochen.
- Ein Programmfehler in einem Dialog schließt diesen Dialog; Paxon NT läuft weiter.
- Die Releases enthalten kein Flatpak und kein Snap mehr; unter Linux das .deb, das .rpm, das
  Arch-Paket oder das AppImage nehmen.

## Paxon NT 4.0.4032 (Build 4032, 2026-12-17)

- Neues Gerät Soundmodem (experimentell, noch nicht auf der Frequenz ausprobiert): die Soundkarte
  als Modem, ohne weiteres Programm, unter Windows, macOS und Linux. 300 Baud AFSK (1600/1800 Hz),
  1200 Baud AFSK (1200/2200 Hz) und 9600 Baud FSK nach G3RUH; Aufnahme- und Wiedergabegerät,
  Sendepegel und die PTT: keine (VOX), RTS oder DTR einer seriellen Schnittstelle oder ein GPIO-Pin
  eines USB-Soundchips der CM108-Familie. Von der WA8LMF TNC Test CD dekodiert der Demodulator für
  1200 Baud 1036 Frames von Titel 1 und 1017 von Titel 2. Vorwärtsfehlerkorrektur (Einstellungen ›
  Geräte › Soundmodem › Fehlerkorrektur): Frames gehen als reines AX.25, als FX.25 (für
  AX.25-Stationen weiter lesbar) oder als IL2P, mit oder ohne dessen CRC; empfangen werden alle
  zugleich.
- FlexNet auf einem 64-Bit-Windows: Braucht `flxapi32.dll` Administratorrechte, die Paxon NT nicht
  hat, startet Paxon NT sein Hilfsprogramm noch einmal mit ihnen (eine Abfrage der
  Benutzerkontensteuerung) und läuft selbst ohne sie weiter. Wird eine DLL nicht gefunden, nennt die
  Meldung die versuchten Pfade und den Grund des Systems.
- Einstellungen › Geräte › Hinzufügen zeigt alle Gerätearten ohne Blättern.
- Eine Listenzelle, deren Text abgeschnitten ist, zeigt den ganzen Text als Hinweis unter der Maus.

## Paxon NT 4.0.4031 (Build 4031, 2026-12-16)

- Dialoge und Menüs benutzen Segoe UI 9, die Schrift von Windows 11. Wo das System keine Segoe UI
  hat (macOS, Linux), bringt Paxon NT Selawik mit, Microsofts offenen Ersatz mit denselben Maßen;
  die Linux-Pakete enthalten Wines Tahoma nicht mehr.
- Mehr Abstand zwischen untereinander stehenden Kontrollkästchen und Optionsfeldern; der
  Einstellungsdialog wird so breit, dass seine Register in eine Zeile passen.
- Bei Anzeigeskalierung (125 % bis 200 %) haben die Buchstaben die Abstände wie in Windows, ohne
  dass zwischen einigen ein Pixel zu viel liegt.
- Das Menü „Hilfe“ heißt jetzt „Info“: „Website“ öffnet paxon.app, dann folgen „Nach Updates
  suchen“ und „Über“. „Stationen“ steht jetzt unter „Extras“, vor „Sprache“; „Datenbank reparieren“
  ist weg.
- Die Felder F und M der Statuszeile haben Platz für „dama“ und für ein MaxFrame bis 127.
- Der behaltene Text in der Eingabezeile eines Kanals, der beim Start nicht aktiv war, zeigt beim
  Wechsel dorthin sein Ende; sie sah leer aus, bis man etwas tippte.
- Aus der Eingabezeile gesendeter Text bleibt als gesendet gekennzeichnet, wenn die Einstellungen
  bestätigt werden.
- Die Stationskennung (SID) und //version nennen die Version mit ihrem Build (Paxon-4.0.4031 statt
  Paxon-4.0.0).

## Paxon NT 4.0.4030 (Build 4030, 2026-12-16)

- Bearbeiten › Suchen (Strg+F) durchsucht die Konsole des aktiven Kanals: Solange der Dialog offen
  ist, sind alle Treffer gelb hinterlegt, er zählt sie, und „Weitersuchen“ (auch Strg+G) markiert
  einen nach dem anderen, aufwärts oder abwärts, auf Wunsch mit Groß-/Kleinschreibung. Auch ein
  Treffer, der über das Zeilenende umbrochen ist, wird gefunden.
- Ansicht › Link-Inspektor zeigt, wie der Link des aktiven Kanals arbeitet: den Weg, Diagramme der
  letzten fünf Minuten (Durchsatz, unquittierte Frames gegen MaxFrame, T1 und SRTT, wiederholte
  Frames und Versuche) und Zähler der gesendeten, wiederholten und empfangenen I-Frames, der
  REJ-Frames und der Bytes. Hostmode-TNCs und FlexNet machen Layer 2 selbst: Dort zeigt er, was das
  Gerät meldet.
- Kopierter Konsolentext geht über am Zeilenende umbrochene Zeilen hinweg weiter: Eine umbrochene
  Zeile wird nicht mehr durch einen Zeilenumbruch geteilt.
- Ein deaktiviertes AXUDP-Gerät zeigt seinen Namen auch nach „Deaktiviert“.

## Paxon NT 4.0.4029 (Build 4029, 2026-12-16)

- AXUDP-Geräte können einen Namen haben (Einstellungen › Geräte › Eigenschaften, freiwillig). Er
  steht nach dem Status des Geräts („Bereit - DB0XYZ“) und benennt den Kanal im Verbinden-Dialog
  („AXUDP DB0XYZ“); ein neuer Name braucht keinen Neustart des Geräts. Ohne Namen zeigt der
  Verbinden-Dialog wie bisher die Adresse der Gegenstation.
- Die Geräteliste und das Fenster „Gerätestatus“ zeigen die Adresse der Gegenstation („host:port“)
  eines AXUDP-Geräts unter „Parameter“, nicht mehr nach seinem Status.

## Paxon NT 4.0.4028 (Build 4028, 2026-12-15)

- Webadressen in den Konsolen (`http://`, `https://` und `www.`) sind unterstrichen und öffnen sich
  mit einem Klick im Standardbrowser; über ihnen zeigt die Maus die Hand. Ziehen über eine Adresse
  markiert weiterhin ihren Text. Eine am Ende einer Konsolenzeile umbrochene Adresse ist in beiden
  Zeilen eine Adresse, auch nach einem Neustart.

## Paxon NT 4.0.4027 (Build 4027, 2026-12-15)

- Geräte lassen sich mit dem Kontrollkästchen vor jedem Gerät aus- und wieder einschalten
  (Einstellungen › Geräte, wirksam mit „Übernehmen“). Ein ausgeschaltetes Gerät schließt seinen Port
  und lässt ihn in Ruhe, bis es wieder eingeschaltet wird; so kann man Geräte an derselben seriellen
  Schnittstelle nacheinander ausprobieren. Es erscheint als „Deaktiviert“, behält seine Portnummer
  und seine gespeicherten Verbindungen und wird nicht mit dem Programm gestartet.

## Paxon NT 4.0.4026 (Build 4026, 2026-12-15)

- Dunkelmodus (Einstellungen › Anzeige › Erscheinungsbild: wie das System, hell oder dunkel). Farben
  werden nach ihrer empfundenen Helligkeit abgedunkelt, sodass aus Dunkelblau Hellblau wird;
  kräftige Farben bleiben, ebenso Bilder, Symbole und die von dir gewählten Farben; Konsolen werden
  nur bei hellem Hintergrund dunkel. Die Fensterrahmen folgen, der Einstellung des Systems auch,
  wenn sie sich ändert.
- Schriftgröße der Konsole: Strg+Plus und Strg+Minus oder Strg+Mausrad.
- Das Hauptfenster blinkt in der Taskleiste bei einem ankommenden Connect, solange Paxon NT nicht
  das aktive Programm ist (bei einem ausgehenden nur, solange es minimiert ist).
- Wayland: Dialoge gehören zu ihrem Hauptfenster, modale sind modale Dialoge davon.
- Eingabezeilen: Vom noch nicht gesendeten Text bleiben über einen Neustart höchstens die letzten 20
  Zeilen erhalten, und die Schreibmarke steht in einer leeren Zeile dahinter.
- Stationsdatenbank: Ohne ausgewählte Station lassen sich deren Texte, Klänge und Fernsteuerbefehle
  nicht einstellen.
- Deaktivierte Auswahllisten und Drehfelder werden hell gezeichnet, wie deaktivierte Knöpfe.

## Paxon NT 4.0.4025 (Build 4025, 2026-12-15)

- Monitor: APRS-Frames erscheinen statt ihres Textes als eine lesbare Zeile (Position mit Locator,
  Kurs, Geschwindigkeit und Höhe, Nachrichten, Quittungen, Bulletins, Objekte, Status, Wetter und
  weitergeleitete Frames), in der Sprache des Programms.
- Kernel-AX.25 (experimentell, noch nicht an einem echten Interface ausprobiert): ein
  AX.25-Interface des Linux-Kernels (`ax0` von `kissattach`, `sp0`, `bpq0`, …) als Gerät
  (Einstellungen › Geräte › Hinzufügen, nur Linux). Layer 2 bleibt bei Paxon NT; andere Programme
  auf dem Interface benutzen das Funkgerät mit und erscheinen im Monitor. Braucht `CAP_NET_RAW`
  (`sudo setcap cap_net_raw+ep /usr/bin/paxon`).
- macOS: die Texttasten des Mac in Eingabefeldern und der Eingabezeile: Wahltaste+Links/Rechts
  wortweise, Wahltaste+Rückschritt löscht ein Wort, Befehlstaste+Links/Rechts an die Zeilenenden,
  Befehlstaste+Auf/Ab an die Textenden, Befehlstaste+Rückschritt bis zum Zeilenanfang.
- Anzeigeskalierung über 100 %: Beschriftungen und Meldungsfenster umbrechen nach der Breite, in der
  ihr Text gezeichnet wird, sodass keine Zeile und kein Buchstabe abgeschnitten ist, und die
  Schreibmarke steht zwischen den Zeichen.
- Extras › Sprache: OK ist sofort anwählbar.

## Paxon NT 4.0.4024 (Build 4024, 2026-12-15)

- Niederländisch als Programmsprache (Extras › Sprache), mit niederländischem Installer unter
  Windows.
- Eingabezeilen: Über einen Neustart bleiben nur die noch nicht gesendeten Absätze erhalten, und die
  Schreibmarke steht an ihrem Ende.
- macOS: Das Disk-Image öffnet sich als Fenster mit Paxon, „Programme“ und einem Pfeil dazwischen;
  die App darin enthält keine Finder-Informationen mehr und besteht damit strenge
  Signaturprüfungen.

## Paxon NT 4.0.4023 (Build 4023, 2026-12-14)

- Hostmode-TNCs unter Windows: RTS bleibt jetzt an, statt den Daten zu folgen. Mit der früheren
  Einstellung konnte der serielle Treiber von Windows nach langem Betrieb beim Schließen des Ports
  hängen: Das Programm ließ sich nicht beenden, auch nicht im Task-Manager, und der Port blieb
  belegt, bis Windows neu startete. Die Schritte beim Beenden des Programms stehen in paxon.log.
- Sprachen: Nach einem Wechsel der Sprache unter Extras › Sprache erscheinen die Gerätezustände
  (Statuszeile, Einstellungen › Geräte, Gerätestatus) sofort in der neuen Sprache.

## Paxon NT 4.0.4022 (Build 4022, 2026-12-14)

- Sprachen: Der Wechsel von Portugiesisch zu einer anderen Sprache unter Extras › Sprache endet
  nicht mehr mit „Unerwarteter Fehler“.

## Paxon NT 4.0.4021 (Build 4021, 2026-12-14)

- Sprachen: Portugiesisch (europäisch), zu wählen unter Extras › Sprache; auch der Installer
  spricht es.
- Übersetzungen: Englisch, Französisch, Spanisch, Italienisch und Portugiesisch mit dem deutschen
  Original verglichen; falsche Bedeutungen, unübersetzte Texte, Schreibfehler und uneinheitliche
  Begriffe korrigiert.
- Dialoge: Felder und Knöpfe sind breiter, wo übersetzte Texte nicht passten, sodass sie keine
  Abkürzungen brauchen (Passwort, Baudrate, Farbdialog, Stationsliste, PR430-Ablage, Seite
  „Dateien“).
- Linux: Unter X11 öffnet sich das Hauptfenster dort, wo es geschlossen wurde; Fensterverwaltungen,
  die neue Fenster selbst platzieren, behalten jetzt seine gespeicherte Position bei.

## Paxon NT 4.0.4020 (Build 4020, 2026-12-14)

- Windows 7: ein Setup und ein Zip für Windows 7 SP1 und neuer (32 Bit). Mit dem Setup installiert,
  aktualisiert sich das Programm selbst; ein installiertes Delphi-Paxon bleibt daneben bestehen.
- Hilfe › Über zeigt nach der Version die Prozessorarchitektur (x64, x86, arm64).
- Einstellungen: Die Seiten für Texte, Fernsteuerbefehle und Klänge zeigen ihre Listen wieder; kein
  Kontrollkästchen „Eigener Klang“ liegt mehr über der Überschrift der Klanggruppe.
- Linux: Das Hauptfenster behält seine Größe; unter X11 wächst es nicht mehr bei jedem Start um
  seinen Rahmen, unter Wayland wird die Größe ohne Position gespeichert.
- Klänge: Lässt sich die Standardausgabe des Systems nicht als solche öffnen (Windows 7), spielt sie
  das Gerät ab, das gerade Standard ist.
- Serielle Ports: Schreiben wartet unter Windows nicht mehr auf das Gerät, sodass ein langsamer TNC
  das Programm nicht aufhält. Beim Schließen hat das noch Wartende eine Sekunde, um
  hinauszugehen, der Rest wird verworfen, wie in Paxon 3.19: Das Programm endet und gibt den Port
  auch nach langem Betrieb frei.

## Paxon NT 4.0.4019 (Build 4019, 2026-12-14)

- Sprachen: Spanisch und Italienisch, zu wählen unter Extras › Sprache; auch der Installer spricht
  sie.
- AX.25 2.2: Modulo 128 mit SABME, Aushandeln der Linkparameter mit XID, SREJ und segmentierte
  Frames. Eine Station, die SABME mit DM oder FRMR beantwortet, wird mit AX.25 2.0 verbunden. Die
  Seite „AX.25“ eines Geräts legt die Version (2.0, 2.2 annehmen, mit 2.2 verbinden), das MaxFrame
  für Modulo 128 und den kürzesten Linkausfall (@L) fest.
- AX.25: Gekreuzte SABM und DISC, TEST- und XID-Frames, ein unaufgefordertes DM und ein Reset, der
  die wartenden Daten behält, werden behandelt, wie AX.25 2.2 es vorschreibt. Ein noch einmal
  gesendeter alter I-Frame (unsere Quittung ging verloren) wird mit RR statt REJ quittiert, sodass
  die Gegenstation nicht alles danach noch einmal sendet.
- Seite „Dateien“: Schalter, um empfangene 7Plus-Dateien zu dekodieren und danach ihre Teile zu
  löschen.
- Stationsdatenbank: Der Stationstyp eines Rufzeichens gilt nur für das Rufzeichen mit dieser SSID;
  SSID 0 übernimmt den des Rufzeichens ohne SSID.
- Statuszeile: „dama“ nur bei einem DAMA-Link, ein kurzes T1 (AXUDP) als F1; Beschriftungen bleiben
  in ihrem Feld, und das Feld für den Dateinamen wächst wie in Paxon 3 bis auf 270 Pixel.
- Menüs: Alt+Tab schaltet die Menüzeile nicht mehr in den Menümodus; offene Menüs schließen sich,
  wenn Paxon den Fokus verliert.

## Paxon NT 4.0.4018 (Build 4018, 2026-12-13)

- 7Plus: Empfangene Dateien werden dekodiert, sobald alle Teile da sind, nach den Quellen von 7PLUS
  2.25: Zeilen mit einem falschen Zeichen werden repariert, die Teile danach gelöscht, für fehlende
  oder beschädigte Zeilen entsteht eine `.err`-Datei für den Absender, und die Korrekturdatei
  (`.cor`) vervollständigt die Datei, sobald sie empfangen ist. Empfangene Dateien landen im
  Download-Ordner.
- Umlaute: Verbindungen senden Latin-1 (Windows-1252), wenn Verbindung › Zeichensatz nicht UTF-8
  oder Automatisch sagt. Empfangene Umlaute werden unabhängig davon in Latin-1 und UTF-8 erkannt.
- Linux: Das automatische Update eines AppImage, das den Namen seines Releases trägt, gibt dem neuen
  dessen neuen Namen, sodass der Name die Version verrät.

## Paxon NT 4.0.4017 (Build 4017, 2026-12-13)

- Umlaute: Empfangener Text wird Zeichen für Zeichen gelesen, als UTF-8, wo die Bytes ein
  UTF-8-Zeichen bilden, sonst wie bisher als Windows-1252, sodass sowohl Latin-1- als auch
  UTF-8-Stationen ihre Umlaute zeigen. Eine Station, die UTF-8 schreibt, bekommt UTF-8 zurück.
  Verbindung › Zeichensatz (Automatisch, Latin-1, UTF-8) legt ihn für eine Verbindung fest. Die
  DOS-Umlaute sind weg.
- Eigene Rufzeichen: Ein Connect nimmt zuerst eine SSID, die keine andere Verbindung benutzt, sodass
  sich zwei Wege zur selben Station nicht mehr mit demselben Rufzeichen treffen. Ein neues eigenes
  Rufzeichen bekommt alle SSIDs.
- Digipeater: „*** connected to“ zählt nach jeder eigenen Zeile, sodass Kurzbefehle eines Knotens
  wie „mail“ weiter zur Mailbox und ihren Funktionen führen.
- DAMA: AATiS, 6PACK und PR430 beantworten einen Poll sofort, ohne auf einen freien Kanal zu warten.
- Linux: Das AppImage legt seinen Menüeintrag und sein Symbol für den Benutzer an, sodass GNOME sein
  Symbol zeigt.

## Paxon NT 4.0.4016 (Build 4016, 2026-12-13)

- AATiS AS296/AS607: Gehen mehrere Frames zusammen hinaus (etwa ein I-Frame mit der Antwort auf
  einen DAMA-Poll), kommen wieder alle auf die Frequenz; in 4.0.4015 war es nur der erste. Lesen und
  Senden benutzen eigene Handles, sodass keines auf das andere wartet; der Gerätestatus zeigt die
  Firmware-Version des Modems.
- 6PACK und Mehrport-KISS-TNCs: Mehrere Geräte teilen sich eine serielle Schnittstelle, eines für
  jede TNC-Nummer oder jeden KISS-Port, sodass sich zum Beispiel beide Modems eines TNC3S benutzen
  lassen.
- Linux: Die Fenster zeigen in der Taskleiste das Symbol des Programms, auch wenn es als AppImage
  läuft.
- Eingabezeilen: Vorausgeschriebener, noch nicht gesendeter Text bleibt erhalten, wenn das Programm
  geschlossen und wieder gestartet wird.
- Windows: Ein Fenster am Bildschirmrand oder dort angedockt behält beim nächsten Start seinen Platz.
- Meldungsfenster: Bei einer Anzeigeskalierung von 175 % ist keine Zeile mehr abgeschnitten.

## Paxon NT 4.0.4015 (Build 4015, 2026-12-13)

- Neues Programmsymbol.
- Zeitstempel (Einstellungen, Allgemein): die Uhrzeit auf die Millisekunde vor jeder Monitorzeile
  und Datum und Uhrzeit am Ende von „Verbunden mit“ und „Getrennt von“.
- AATiS AS296/AS607: Frames gehen sofort hinaus. Vorher konnte das Lesen des Modems das Senden
  aufhalten, vor allem unter Linux und auf langsamen Rechnern, sodass Antworten an einen DAMA-Master
  spät und mehrere zusammen kamen.
- KISS, 6PACK, PR430 und AATiS: Die Frames einer Aussendung gehen zusammen an das Gerät und warten
  nur einmal auf einen freien Kanal.
- Direwolf: Paxon NT kann Direwolf auf diesem Rechner starten, wenn er nicht läuft, mit seinem
  Programm und seiner Konfigurationsdatei. Fehlt Direwolf oder ein AATiS-Modem beim Öffnen des
  Ports, bleibt der Port nicht mehr im Fehlerzustand; er geht in Betrieb, sobald das Gerät da ist.
- DAMA: Als Digipeater gehen die Frames des Masters und die Antwort der Station, die er über uns
  pollt, sofort hinaus. Antworten einer Verbindung, die endet, während der Master den Kanal hält,
  gehen nicht mehr verloren.
- AX.25: Daten, die kurz vor einem Disconnect oder Verbindungsfehler ankommen, werden angezeigt;
  weniger unnötige Polls auf langsamen Wegen; eine Verbindung, deren Disconnect unbeantwortet
  bleibt, endet nach der eingestellten Zahl von Versuchen.
- Hostmode: Ein Disconnect nach den Daten wartet, bis sie ganz an den TNC gegangen sind; Daten von
  Verbindungen, die beim Beenden des Programms bestehen bleiben, erreichen den TNC.
- Moderne Konsolenschrift: „Paxon Modern“, dieselbe Schriftdatei wie in der Delphi-Version von Paxon,
  mit ihren alternativen Zeichen.

## Paxon NT 4.0.4014 (Build 4014, 2026-12-13)

- Schnellere Erholung nach einem verlorenen Frame: Fehlt ein Frame der Gegenstation, fordert Paxon
  NT ihn jetzt immer mit REJ noch einmal an. Vorher konnte ein eigener I-Frame oder Poll zur selben
  Zeit an die Stelle des REJ treten, und die Gegenstation wiederholte den Frame erst nach ihrem
  eigenen Timeout. Das gilt auch auf einem Kanal, den ein DAMA-Master steuert.
- Kann Paxon NT keine weiteren Daten annehmen, sagt es das der Gegenstation sofort (RNR) statt erst
  mit seiner nächsten Quittung.
- Kann es wieder Daten annehmen, während es auf die Antwort auf den eigenen Poll wartet, pollt es
  kein zweites Mal mehr; es darf nur ein Poll offen sein.
- DAMA: Auf einem Kanal, den ein DAMA-Master steuert, sendet Paxon NT nicht mehr, ohne gepollt zu
  sein, auch nicht mit einer zweiten Verbindung am selben Port oder nach einem Poll, den es nicht
  beantworten musste. Eigene Frames, die der Master nicht hat, werden auch dann noch einmal
  gesendet, wenn der Master mit eigenen Daten pollt. Ein Disconnect, dessen Antwort verloren ging,
  wird sofort statt nach 3 Minuten wiederholt, und andere Verbindungen am Port scheitern nicht mehr,
  während sie auf den Master warten.
- Timeouts auf einem Funkkanal unbekannter Geschwindigkeit (KISS, 6PACK, Direwolf) schrumpfen nicht
  mehr auf Sekundenbruchteile; dadurch pollte Paxon NT viel zu oft.

## Paxon NT 4.0.4013 (Build 4013, 2026-12-12)

- Die Symbole sind immer die in Echtfarben; die Option „Symbole in Echtfarben anzeigen“ gibt es unter
  Einstellungen › Erweitert nicht mehr, wie in Paxon 3.14.
- Meldungsfenster umbrechen Zeilen dort, wo die Texte es tun.

## Paxon NT 4.0.4012 (Build 4012, 2026-12-12)

- DAMA: Paxon NT arbeitet als DAMA-Slave, wie FlexNet es tut. Solange ein DAMA-Master den Kanal
  steuert, sendet es nur, wenn der Master pollt, sendet selbst keine Polls und weist KISS-, 6PACK-,
  PR430- und AATiS-Geräte an, zu senden, sobald der Kanal frei ist.
- Weniger Verbindungsfehler: Ein Link scheitert nach N2 Versuchen jetzt nur, wenn die Gegenstation
  eine Zeit lang nicht geantwortet hat. Diese Zeit ist der neue Parameter @L, vorgegeben 90 s; @L 0
  verhält sich wie bisher. Kurzer Schwund bei 9600 Baud oder kurze Aussetzer über AXUDP beenden
  keine Links mehr. Frames, die in falscher Reihenfolge ankommen, werden auch behalten, wenn
  dazwischen mehrere fehlen.
- T2 richtet sich nach der Geschwindigkeit des Funkkanals. Auf einem Kanal bekannter Geschwindigkeit
  ist es mindestens die Sendezeit des nächsten Frames; bei KISS, 6PACK und Direwolf misst Paxon NT
  die Geschwindigkeit. Die Gegenstation bekommt jetzt eine Quittung für einen ganzen Burst statt
  einer je Frame.
- T1 beginnt erst, wenn die dem Gerät übergebenen Frames gesendet sein können. Bei 1200 Baud und
  großem MaxFrame werden lange Bursts nicht mehr wiederholt, bevor sie hinausgegangen sind.
- Neue Versionen: Beim ersten Start fragt Paxon NT, ob es nach neuen Versionen suchen darf; stimmst
  du zu, fragt es bei jedem Start und dann stündlich bei GitHub nach (Einstellungen › Erweitert,
  Hilfe › Nach Updates suchen). Mit dem Windows-Installer, als macOS-App oder als AppImage
  installiert, lädt es eine neue Version auf Wunsch, prüft sie gegen die Prüfsummen des Releases und
  installiert sie. Dies ist das erste Release, das das kann: Updates funktionieren ab dem nächsten.
- Die moderne Konsolenschrift benutzt die alternativen Formen der IBM Plex Mono für ß (nicht mehr wie
  ein B), g, l und #.
- Alle Dialogtexte passen mit Wines Tahoma, der Schrift der Linux-Pakete: breitere Beschriftungen und
  Spalten, ein breiterer Einstellungsdialog. „Gerät hinzufügen“ zeigt alle acht Arten ohne Blättern.

## Paxon NT 4.0.4011 (Build 4011, 2026-12-12)

- Neues Gerät: die AATiS-USB-Modems AS296 und AS607 (9600 und 4800 Baud FSK, 1200 Baud AFSK und die
  beiden Satellitenbetriebsarten), ohne Treiber. Paxon NT stellt Betriebsart und TXDELAY ein und
  übernimmt Layer 2 und den Kanalzugriff selbst; unter Linux installieren die Pakete eine udev-Regel
  für das Modem.
- Neues Gerät: der Transceiver PR430, angesteuert wie von seinem FlexNet-Treiber `pr430.dll`.
  Frequenz, Ablage, Betriebsart und Sendeleistung werden in den Geräteeinstellungen festgelegt,
  Frequenz und Betriebsart erscheinen im Status; der Gerätestatus kalibriert ihn.
- Neues Gerät: Direwolf (und andere Programme, die KISS über TCP anbieten), vorgegeben
  `localhost:8001`. Der Status zeigt Direwolfs Version; solange Direwolf nicht läuft, versucht Paxon
  NT alle 5 Sekunden, sich zu verbinden.
- 6PACK arbeitet wie der FlexNet-Treiber `6pack.dll`: ein Ring von bis zu sieben TNCs (die Nummer des
  TNC steht im Feld für den KISS-Port), Keepalive, Frames erst nach ihrer Ankündigung und
  Kalibrierung über das Kontextmenü des Gerätestatus.

## Paxon NT 4.0.4010 (Build 4010, 2026-12-12)

- Neue Konsolenschrift IBM Plex Mono, von Anfang an eingeschaltet; Einstellungen › Anzeige › „Moderne
  Schrift“ schaltet auf Paxons eigene Schrift zurück.
- Text wird geglättet, wie das System es tut: ClearType (mit dessen Kontrast) unter Windows, die
  Einstellung des Desktops unter Linux, grau unter macOS.
- Windows bei 125 % oder 150 %: Die klassische Konsolenschrift wird wie in Paxon 3 geglättet statt um
  ganze Pixel vergrößert, sodass ihre Striche wieder gleich breit sind.
- Ein Doppelklick in einer Konsole markiert das Wort unter der Maus.
- Symbolleisten: Symbole springen nicht mehr unter der Maus, benachbarte Knöpfe halten einen Pixel
  Abstand, eine umbrochene Symbolleiste zeigt keine leere Zeile mehr; eine Bildlaufleiste bleibt
  nicht mehr gedrückt.
- Übertragungen: Eine vollständige DIDADIT-Teildatei ohne ihren Index wird fortgesetzt statt neu
  empfangen; ein Lesefehler beim Senden einer Textdatei bricht die Übertragung ab; das Ende einer
  überlangen Zeile gilt nie als Kopfzeile einer Übertragung.
- Hostmode hält seine kurzen Wartezeiten ein (sie dauerten je 100 ms); ein Link-Gerät, das beim
  Starten scheitert, schließt seinen Port mit einem Fehler; wiederhergestellte Pactor-Links behalten
  ihr Kennzeichen.
- Einstellungen: Von Wine geschriebene `.reg`-Dateien werden richtig gelesen; eine über einen
  symbolischen Link erreichte Einstellungsdatei bleibt beim Speichern verlinkt.

## Paxon NT 4.0.4009 (Build 4009, 2026-12-11)

- Linux (X11): Die seit 4.0.4006 falsche Anzeigeskalierung ist korrigiert. Die Skalierung, die die
  Schrift-DPI des Desktops (`Xft.dpi`) angeben, wird auf das nächste Viertel gerundet (z. B. 101 dpi
  → 100 %, 120 dpi → 125 %), eine aus der Monitorgröße geschätzte auf einen ganzen Faktor, wie vor
  4.0.4006. Text und Symbole sind wieder scharf, und Fenster haben ihre gewohnte Größe. Windows,
  macOS und Wayland sind unverändert.

## Paxon NT 4.0.4008 (Build 4008, 2026-12-11)

- Neu: Linux auf 32-Bit-x86 (i686), als `.deb` für Debian i386 (z. B. Debian 12) und als `.tar.gz`.
- Korrigiert für 32-Bit-Systeme: Breiten von Platzhaltern und Dateilängen hängen nicht mehr von der
  Wortgröße ab.

## Paxon NT 4.0.4007 (Build 4007, 2026-12-10)

- Eine neue Sprache (Extras › Sprache) gilt sofort, ohne Neustart; offene Fenster werden an Ort und
  Stelle umgeschaltet.
- KISS und 6PACK: Ein serieller Port, der verschwindet (USB-Adapter abgezogen), wird wie beim
  Hostmode alle 5 Sekunden wieder geöffnet.
- Fensterpositionen werden mit ihrer Anzeigeskalierung gespeichert und kommen auf Monitoren mit
  verschiedener Skalierung an dieselbe Stelle zurück.
- An Delphi-Paxon 3.10 angeglichen: ein Fehlerklang für einen abgelehnten AutoBIN-Header (`#NO#`),
  Import empfangener PGP-Schlüssel mit `import-clean,import-minimal`, eine Textdatei mit einer BOM,
  die kein UTF-8 ist, wird ohne die BOM gesendet, wie sie ist.

## Paxon NT 4.0.4006 (Build 4006, 2026-12-10)

- Windows: Dialoge haben ihre Titelleiste wieder (sie fehlte in 4.0.4005).
- Anzeigeskalierung von 125 %, 150 % und 175 % wird direkt und scharf gezeichnet statt gestreckt.
- Linux-Pakete für arm64 (z. B. Raspberry Pi OS 64 Bit): deb, rpm, Arch, AppImage und tar.gz.
- Dateiübertragung:
  - DIDADIT nimmt Daten nur bis 64 Blöcke über das Angekommene hinaus an; Teildateien in
    `Incomplete Files` verfallen nach 30 Tagen und dürfen höchstens 8 GiB oder die Hälfte des freien
    Platzes belegen.
  - Neue Einstellung „Automatischer Empfang“: immer, nicht von Mailboxen und Digipeatern, oder nie.
  - Textdateien in UTF-8 werden als Windows-1252 gesendet, ebenso die Mitteilungen, die Paxon selbst
    sendet.
  - AutoBIN spielt nach einem CRC-Fehler den Fehlerklang.
- PGP: Schlüssel anderer Stationen kommen in Paxons eigenen Schlüsselbund (`Station Keys` im
  Datenordner), nicht in deinen persönlichen.
- AX.25: Frames mit ungültigen Rufzeichen erscheinen nur im Monitor; ein nach den Daten verlangter
  Disconnect übersteht einen Link-Reset; SSIDs nur `-0` bis `-15` (alte Formen werden umgewandelt);
  Flusssteuerung beim Empfang wie in Delphi-Paxon (RNR, wenn das Programm nicht nachkommt).
- Ein Hostmode-TNC, dessen serieller Port verschwindet (USB-Adapter abgezogen), wird alle 5 Sekunden
  wieder geöffnet.
- Je Einstellungsdatei läuft nur ein Paxon (`paxon.lock`); ein zweiter Start holt das erste in den
  Vordergrund.
- Fensterpositionen, Verlauf und gehaltene Verbindungen stehen in `state.toml` neben `paxon.toml`,
  sodass sich die Einstellungsdatei nur ändert, wenn sich Einstellungen ändern.
- Farbdialog übersetzt; Zugriffstasten, Doppelpunkte und nicht passende Texte auf Englisch und
  Französisch angeglichen; Datum und Zahlen richten sich unter Linux und macOS nach der
  Spracheinstellung des Systems.

## Paxon NT 4.0.4005 (Build 4005, 2026-12-10)

- Neue Fensterschicht (winit 0.31): Eingabemethoden, Ablegen von Dateien unter Linux und macOS.
- Schnelleres Zeichnen: Menülayouts werden zwischengespeichert, Konsolenzeilen in zusammenhängenden
  Stücken gezeichnet, und die Stationsdatenbank wird gespeichert, ohne das Programm anzuhalten.
- Innerer Umbau nach dem Review (Core, Geräte, Übertragungen, Formulare) ohne sichtbare Änderungen.
- Korrigiert: Zwei Steuerelemente des Einstellungsdialogs hatten denselben Namen.
- Das README gibt es auch auf Deutsch.

## Paxon NT 4.0.4004 (Build 4004, 2026-12-09)

- Korrekturen und Härtung nach einem vollständigen Code-Review: Der AX.25-Layer, die
  Dateiübertragung und die Fernsteuerbefehle sind robuster gegen fehlerhafte oder böswillige
  Eingaben der Gegenstation.
- Die Einstellungsdatei `paxon.toml` trägt eine Formatversion; eine beschädigte Datei wird beiseite
  gelegt und gemeldet statt überschrieben, die Datei einer neueren Version wird nie überschrieben.
- Übernimmt die Änderungen von Delphi-Paxon 3.9 (Build 3035).
- Dialoge bleiben nicht mehr über anderen Programmen; unter macOS öffnen sich die Dialoge der
  Einstellungen vor diesen.
- Die Klangausgabe meldet keine Pufferunter- und -überläufe mehr (macOS).

## Paxon NT 4.0.4003 (Build 4003, 2026-12-09)

- Der Startbildschirm und der Dialog „Über“ zeigen die Version.
- macOS: keine Endlosschleife mehr, während der Startbildschirm zu sehen ist.
- Die Dateien der Releases tragen die dreiteilige Version im Namen (`Paxon-4.0.4003-...`).
- macOS: Homebrew installiert Paxon NT (`brew install --cask udvlp/tap/paxon`).

## Paxon NT 4.0.4002 (Build 4002, 2026-12-09)

- Das erste Release von Paxon NT: Paxon neu geschrieben in Rust, mit Paxons Aussehen wie unter
  Windows 11, seinen Funktionen, Einstellungen und Dateien, für Windows, macOS und Linux.
- Windows: Installer und Zip; Verknüpfungen und der Deinstallationseintrag heißen „Paxon NT“.
- macOS: ein Disk-Image. Linux: deb, rpm (Fedora und openSUSE), Arch-Paket, AppImage, Flatpak, Snap
  und tar.gz.
