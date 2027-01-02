# PaxNet auf einem Rechner ohne Desktop

Eine Anleitung vom Paket bis zum laufenden Knoten, für einen Raspberry Pi oder einen Server mit
Linux und systemd. Gebraucht wird nur der Core, das Paket `paxon-core`; alles steht in einer Datei.
[English](PAXNET.md)

1. [Installieren](#1-installieren)
2. [Einstellungen schreiben](#2-einstellungen-schreiben)
3. [Prüfen](#3-prüfen)
4. [Dienst einschalten](#4-dienst-einschalten)
5. [Testen](#5-testen)
6. [Später etwas ändern](#6-später-etwas-ändern)
7. [Ein Fenster auf einem anderen Rechner](#7-ein-fenster-auf-einem-anderen-rechner)
8. [Sicherung und Update](#8-sicherung-und-update)
9. [Schlüssel der Einstellungsdatei](#9-schlüssel-der-einstellungsdatei)
10. [Wenn etwas nicht geht](#10-wenn-etwas-nicht-geht)

## 1. Installieren

Nimm das Paket `paxon-core` für dein System von den
[Releases](https://github.com/udvlp/Paxon-NT/releases/latest); `paxon`, das Fenster, brauchst du
nicht. `dpkg --print-architecture` nennt die Architektur: `arm64` für ein Raspberry Pi OS mit 64
Bit, `armhf` für das mit 32 Bit (ab Debian 13), `amd64` für einen PC.

| System | Befehl |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

Das Paket legt das Konto `paxon` mit dem Ordner `/var/lib/paxon` an und schaltet nichts ein.

## 2. Einstellungen schreiben

Der kurze Weg fragt im Terminal alles ab: Rufzeichen, Ports, Nachbarn, Begrüßung, Sysop und den
Zugang für ein Fenster auf einem anderen Rechner.

```
sudo paxon-core --setup-paxnet
```

Er schreibt die Datei, schaltet den Dienst ein und zeigt, wie es ihm geht; weiter geht es dann mit
[Schritt 5](#5-testen). Noch einmal aufgerufen, schlägt er vor, was eingestellt ist, und lässt in
Ruhe, wonach er nicht fragt.

Der andere Weg ist, die Datei selbst zu schreiben. Der Dienst liest `/var/lib/paxon/paxon.toml`. Fang mit dem Beispiel an, das deinem Vorhaben am
nächsten kommt; sie liegen in `/usr/share/doc/paxon-core/examples`
([packaging/examples](packaging/examples) im Quelltext):

| Beispiel | Was es ist |
|---|---|
| `paxnet-axudp.toml` | ein AXUDP-Link zu einem anderen Knoten, kein Funk |
| `paxnet-kiss.toml` | ein KISS-TNC auf einem Funkkanal und ein AXUDP-Link |
| `paxnet-flexnet.toml` | zwei Funkkanäle, ein FlexNet-Nachbar, eine Mailbox |

```
sudo install -o paxon -g paxon -m 640 /usr/share/doc/paxon-core/examples/paxnet-kiss.toml /var/lib/paxon/paxon.toml
sudo nano /var/lib/paxon/paxon.toml
```

Jedes `[[devices]]` ist ein Port, und PaxNet ist auch ein Gerät, `type = "node"`. Worauf es ankommt:

* **Serielle Ports mit ihrem Namen.** `sudo paxon-core --list-devices` zeigt die seriellen Ports,
  AATiS-Modems und Soundkarten so, wie sie in der Datei stehen müssen. Bei einem USB-Gerät ist das der
  Name aus `/dev/serial/by-id`, der gleich bleibt; `/dev/ttyUSB0` kann nach einem Neustart ein anderes
  TNC sein.
* **Nummern der Ports.** Benutzer, Nachbarn und der Sysop nennen einen Port mit seiner Nummer. Ohne
  `port_numbers` ist das sein Platz in der Datei, gezählt ab 0. Trag sie wie in den Beispielen ein,
  dann verschiebt ein später ergänztes Gerät sie nicht.
* **Namen der Ports.** `port_numbers`, `closed_ports` und die anderen Listen von Ports nehmen einen
  Namen wie `KISS:/dev/ttyACM0:0` oder `AXUDP10093 DB0ABC`. `paxon-core --check` zeigt ihn für jedes
  Gerät: erst die Geräte schreiben, prüfen, dann die Namen übernehmen.
* **Sprache.** `language = "de"` in `[general]` legt fest, in welcher Sprache der Core seine eigenen
  Texte schreibt. Ohne den Eintrag nimmt er die des Systems, wenn sie Deutsch oder Englisch ist,
  sonst Deutsch.
* **AXUDP** braucht seinen lokalen UDP-Port offen in der Firewall (`sudo ufw allow 10093/udp`) und
  hinter einem Router eine Weiterleitung auf diesen Rechner.
* **AXIP** braucht das Recht auf rohe Sockets: `sudo systemctl edit paxon-core.service` mit den
  Zeilen

  ```
  [Service]
  CapabilityBoundingSet=CAP_NET_RAW
  AmbientCapabilities=CAP_NET_RAW
  ```

* **IPKISS** braucht auch ein Recht: über AXUDP `CAP_NET_BIND_SERVICE` für seinen lokalen UDP-Port 93
  (wie für jeden unter 1024), über AXIP `CAP_NET_RAW`. Du vergibst es genauso; mehrere stehen in einer
  Zeile, mit Leerzeichen dazwischen. Im TNC muss dieser Rechner als Ziel eingetragen sein, und Port 93
  muss in der Firewall offen sein (`sudo ufw allow 93/udp`).

* **Kommentare gehen verloren.** Der Core schreibt die Datei neu, wenn er endet oder ein Fenster
  oder ein Sysop etwas ändert. Bewahre eine Kopie mit deinen Kommentaren anderswo auf.

## 3. Prüfen

```
sudo paxon-core --check --system
```

Das zeigt die Ports mit Nummer und Name, die Rufzeichen von PaxNet und was nicht stimmt: vertippte
Schlüssel, Zeilen, die sich nicht lesen lassen, Ports, die es nicht gibt, serielle Ports, die fehlen
oder die das Konto `paxon` nicht öffnen darf. Es ändert und startet nichts. Der Exit-Code ist 0 ohne
Befund, sonst 1. Die Meldungen sind englisch.

## 4. Dienst einschalten

```
sudo paxon-core --install-service --system
```

Der Core läuft ab jetzt und nach jedem Start des Rechners. Wer das ausführt, kommt in die Gruppe
`paxon`. `sudo paxon-core --uninstall-service --system` schaltet ihn wieder ab; die Einstellungen
bleiben.

## 5. Testen

```
journalctl -u paxon-core -f
```

zeigt die Ports und wie es ihnen geht, zum Beispiel

```
port 1 (KISS:/dev/ttyACM0:0): kiss
port 2 (AXUDP10093 DB0ABC): axudp
PaxNet: DB0XYZ-0 to DB0XYZ-3, neighbours set: 1, no sysop password
Paxon NT <version> listens on 127.0.0.1:40123 (/var/lib/paxon/paxon.toml)
port 1 (KISS:/dev/ttyACM0:0): ready, /dev/ttyACM0, 9600
PaxNet: neighbour DB0ABC (FlexNet) on port 2 up
```

Wie es ihm gerade geht, zeigt jederzeit

```
sudo paxon-core --status
```

mit dem Zustand der Ports, den Nachbarn von PaxNet, den bekannten Zielen und den Verbundenen.

```
sudo paxon-core --node DL1ABC
```

verbindet dich im Terminal mit PaxNet, mit deinem Rufzeichen und als Sysop, ohne Passwort. `HELP`
nennt die Befehle, `QUIT` oder Strg+D beendet die Verbindung. Danach verbinde dich über Funk oder vom
Nachbarn aus.

Wer in der Gruppe `paxon` ist, braucht für diese beiden Befehle kein `sudo`.

## 6. Später etwas ändern

```
sudo paxon-core --edit
```

öffnet eine Kopie der Datei in deinem Editor (`editor`, `nano` oder dem, den `EDITOR` nennt) und
prüft sie wie `--check`. Erst wenn alles stimmt oder du es so willst, ersetzt sie die Datei, und der
Dienst startet damit neu. `sudo paxon-core --setup-paxnet` stellt noch einmal die Fragen aus
Schritt 2.

Ein Skript schreibt die Datei selbst, prüft sie und startet den Dienst neu:
`sudo paxon-core --check --system && sudo systemctl restart paxon-core`. Prüf immer zuerst: Beim
Neustart schreibt der Core die Datei neu, und ein vertippter Schlüssel ist dann weg.

PaxNet behält seine Verbindungen über einen Neustart von bis zu 15 Minuten.

Die meisten Einstellungen von PaxNet änderst du ohne Neustart an seinem Prompt:
`sudo paxon-core --node DL1ABC`, `H` nennt die Befehle des Sysops. Sie gelten sofort und bleiben. Die
Befehle können auch aus einer Datei oder einem Skript kommen, zum Beispiel
`echo "LINKS" | sudo paxon-core --node DL1ABC`.

Ein Sysop kann das auch über Funk: `SYSOP` fragt nach einzelnen Zeichen aus
`sysop_password`, danach nennt `H` die Befehle. Was den Sysop aussperren könnte, wird nach 10 Minuten
zurückgenommen, wenn es nicht über eine neue Verbindung mit `COMMIT` bestätigt wird; `ROLLBACK`
nimmt es sofort zurück.

## 7. Ein Fenster auf einem anderen Rechner

Paxon auf einem PC zeigt diesen Core mit allen Dialogen, darunter Extras › PaxNet und Ansicht ›
PaxNet-Status. Hast du den Zugang nicht schon in Schritt 2 eingerichtet, fragt das hier nur danach,
im selben Netz oder von außen über ein Relay, und lässt Geräte und PaxNet, wie sie sind:

```
sudo paxon-core --setup-core
```

Die Zugangszeile, die dabei herauskommt, gehört in den Core-Umschalter des Fensters, „Anderen
Rechner hinzufügen“, zusammen mit der genannten Adresse. Im selben Netz öffnest du den TCP-Port 7040
in der Firewall; ein Relay braucht keinen offenen Port.

Von Hand ist es `listen = "0.0.0.0:7040"` in `[general]` für dasselbe Netz oder
`sudo paxon-core --system --relay wss://relay.paxon.app` für das Relay, danach ein Schlüssel für den
PC: `sudo paxon-core --system --add-client laptop --qr`. `--clients` listet die Schlüssel auf,
`--remove-client laptop` nimmt einen zurück.

## 8. Sicherung und Update

```
sudo paxon-core --system --backup /root/paxnet.zip --with-keys
```

legt die Einstellungen in eine Datei; mit `--with-keys` kommen die Passwörter und Schlüssel dazu,
verschlüsselt mit einem Passwort, nach dem es fragt. Zurück geht es so:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxnet.zip --with-keys
sudo systemctl start paxon-core
```

Ein Update ist das neue Paket, installiert wie in Schritt 1, oder

```
sudo paxon-core --install-update latest
```

Das fragt GitHub nach dem neuesten Release, lädt dessen Pakete herunter, prüft sie und installiert
sie, wenn sie neuer sind. Mit einer Version statt `latest` nimmt es diese. Der Dienst startet dabei
von selbst neu.

```
paxon-core --self-update
```

lässt den laufenden Dienst dasselbe tun, ohne `sudo`: Es genügt, Mitglied der Gruppe `paxon` zu sein,
wie es nach der nächsten Anmeldung ist, wer den Dienst eingerichtet hat. Der Befehl wartet, bis der
Dienst in der neuen Version läuft. Ohne Aufforderung wird nichts aktualisiert.

## 9. Schlüssel der Einstellungsdatei

Jeder Schlüssel darf fehlen; dann gilt seine Vorgabe. Zeiten eines TNC zählen in Schritten von 10 ms.

### Jedes Gerät

| Schlüssel | Bedeutung |
|---|---|
| `type` | was es ist: eine der Überschriften unten |
| `disabled` | `true` schaltet das Gerät ab; Vorgabe `false` |
| `lent` | `true` verleiht den Funkport an ein Paxon auf einem anderen Rechner (`paxon` weiter unten): er gehört dann diesem allein; braucht `lend_ports = true` ([Experimente](#experimente)); nicht für `hostmode_serial`, `flexnet`, `node` und `paxon`; Vorgabe `false` |

### `node`

PaxNet selbst, einmal je Datei. „Namen von Ports“ sind die, die `--check` zeigt; bei AXUDP meint das
erste Wort allein (`AXUDP10093`) alle Geräte auf diesem UDP-Port.

| Schlüssel | Bedeutung |
|---|---|
| `call` | Rufzeichen ohne SSID; nötig |
| `ssid_low`, `ssid_high` | erste und letzte SSID, auf die PaxNet hört, 0 bis 15; Vorgabe 0 und 0. Mit der ersten meldet es sich |
| `greeting` | Text nach „PaxNet“ und der Version |
| `info`, `news` | Antworten auf `INFO` und `AKTUELL` |
| `help` | Antwort auf `HELP`; leer: die Liste der Befehle |
| `commands` | eigene Befehle am Prompt, die mit einer Station verbinden, `"Name [Port:]Rufzeichen [Digipeater]"`: `"DX DB0ABC-6"`; `"M -8"` ist SSID 8 des Knotens |
| `timeout` | Minuten ohne Verkehr, bis ein Besucher getrennt wird; Vorgabe 0 = nie |
| `connects` | Verbindungen einer Station zugleich, 0 = beliebig; Vorgabe 16 |
| `port_numbers` | Nummern der Ports, `"Nummer Name"`, bis 99: `"1 KISS:/dev/ttyACM0:0"` |
| `ports_off` | Namen von Ports, auf denen PaxNet nicht arbeitet |
| `link_ports` | Funkkanäle von Hostmode-TNCs und FlexNet, auf denen PaxNet Zugang bietet, mit ihrer ID, `"HM31"`; siehe [unten](#hostmode-tncs-und-flexnet) |
| `closed_ports` | Namen von Ports, auf denen nur Knoten verbinden dürfen |
| `only_ports` | Namen von Ports nur für PaxNet, nicht für eigene Verbindungen von Paxon |
| `links` | Nachbarn, `"Port Rufzeichen [Digipeater] [Art] [Zahl] [Zeichen]"`: siehe unten |
| `horizon` | Ziele mit dieser Laufzeit (1/10 s) und mehr entfallen, 16 bis 5000; Vorgabe 3000 |
| `find_ports` | Namen von Ports, auf denen FlexNet-Nachbarn sich selbst finden |
| `alias` | Alias in NET/ROM, bis zu 6 Zeichen; leer: kein NET/ROM |
| `netrom_ports` | Namen von Ports, auf denen NODES gesendet und angenommen werden |
| `nodes_minutes` | Minuten zwischen den NODES, 0 = keine; Vorgabe 60 |
| `search` | Wege, auf denen `FIND` ruft, `"Port [Digipeater]"` |
| `blocked` | `"[Port:]Muster [Verbindungen]"`, `*` und `?` im Muster: `"DL1ABC"` sperrt die Station, `"2:DL* 3"` erlaubt auf Port 2 je drei Verbindungen |
| `convers` | Partner des Convers, `"[Port:]Rufzeichen [Digipeater]"` oder `"Rechner[:Port]"` im Internet (ohne Angabe 3600) |
| `shared` | Ports an einem Sender, `"Port Port [Baud]"` (ohne Angabe 1200): Sie wechseln sich ab |
| `dama_ports` | Namen von Ports, auf denen PaxNet DAMA-Master ist |
| `sysop_password` | mindestens 20 Zeichen, sonst wird niemand Sysop |
| `mailbox` | die Mailbox von PaxNet, `{ on = true, ssid = 7 }`: siehe [unten](#die-mailbox) |

Ein Nachbar in `links` ist `FLEXNET` (auch ohne Art), `NETROM` (die Zahl ist die Qualität), `INP3`
oder `LOCAL`, eine Station ohne eigenes Netz, etwa eine Mailbox (die Zahl ist ihre höchste SSID).
Statt `LOCAL` genügen am Ende auch FlexNets Zeichen: `"1 DB0MBX-8 $"`, oder `"1 DB0ABC-9 #"` für eine
Station, die am Prompt nur der Sysop sieht (wer ihr Rufzeichen kennt, erreicht sie trotzdem, und die
Nachbarn erfahren von ihr). Mit `"1 DB0MBX-8 @"` prüft PaxNet alle drei Minuten mit einem SABM, ob
die Station da ist; als Antwort genügt UA oder DM. Auf eine, die fehlt, wartet dann kein Anrufer, und
`LINKS` zeigt die Laufzeit. Bei einem FlexNet-Nachbarn schränkt ein Zeichen am Ende ein, was
gemeldet wird:

| Zeichen | Bedeutung |
|---|---|
| `-` | den Nachbarn selbst nicht weitermelden |
| `!` | seine Ziele nicht weitermelden |
| `>` | beides |
| `)` | beides, und Benutzer sehen ihn nicht |
| `+` | um 2000 teurer: nur als Ausweichweg |
| `=` | seine Ziele nicht weitermelden und ihm nichts melden |
| `<` | ihm nichts melden: PaxNet hört nur zu |

### Die Mailbox

PaxNet hat eine eigene Mailbox, bedient wie DieBox: `MAIL` am Prompt führt hinein. Sie ist lokal,
nichts geht an andere weiter; was Besucher dort tun können, steht im
[Handbuch](https://paxon.app/hb/de/paxnet-mailbox). Eingestellt wird sie mit den Schlüsseln von
`mailbox` oder einem Abschnitt `[devices.mailbox]` hinter denen des Geräts `node`:

```toml
[devices.mailbox]
on = true
ssid = 7
boards = ["ALL 90 Everything for everybody", "SYSOP 0 S From the sysop"]
```

| Schlüssel | Bedeutung |
|---|---|
| `on` | `true`: Es gibt sie; Vorgabe `false` |
| `ssid` | eine SSID von PaxNet, nicht die erste, die direkt hineinführt; ohne Angabe nur `MAIL` |
| `greeting`, `info` | Text beim Login, Antwort auf `INFO` darin |
| `boards` | Rubriken, `"Name [Tage] [S] Beschreibung"`: So viele Tage bleibt eine Nachricht, 0 = unbegrenzt, Vorgabe 90; mit `S` schreibt dort nur der Sysop |
| `read_days`, `unread_days` | Tage, die eine persönliche Nachricht nach dem Lesen und eine ungelesene bleibt; 0 = unbegrenzt; Vorgabe 30 und 180 |
| `max_size` | kB einer Nachricht, 1 bis 1000; Vorgabe 64 |
| `max_day` | Nachrichten, die eine Station in 24 Stunden schreiben darf, 0 = beliebig viele; Vorgabe 50 |
| `max_total` | MB aller Nachrichten, 1 bis 1000; Vorgabe 50 |
| `hour` | Stunde, ab der täglich aufgeräumt wird, 0 bis 23; Vorgabe 4 |

Die Nachrichten sind Dateien im Ordner `paxon-mailbox` neben der Einstellungsdatei. `--backup` nimmt
sie mit, außer mit `--without-mail`, und `--status` zählt sie.

### Baken

Jedes `[[beacons]]` ist ein Text, den PaxNet, oder Paxon unter einem eigenen Rufzeichen, immer wieder
sendet. Es steht neben den Geräten, nicht in einem:

| Schlüssel | Bedeutung |
|---|---|
| `text` | der Text, bis zu 256 Zeichen, mit Variablen: siehe unten |
| `channel` | Name des Ports, wie `paxon-core --check` ihn zeigt; `"*"`, wie ohne Angabe: alle |
| `call` | Rufzeichen, unter dem sie gesendet wird; ohne Angabe das von PaxNet: Sie ruht, solange PaxNet nicht läuft |
| `destination` | Ziel und Digipeater; Vorgabe `"BEACON"` |
| `minutes` | wie oft, 1 bis 1440; Vorgabe 30 |
| `active` | `false`: abgeschaltet |
| `restart` | `false`: Sie wird abgeschaltet, wenn der Core neu startet |

Was im Text keine Variable ist, bleibt, wie es ist:

| Variable | Bedeutung |
|---|---|
| `%T`, `%D` | Uhrzeit (`14:05`) und Datum (`2026-12-24`) des Rechners |
| `%Z` | Tag und Uhrzeit in UTC, wie APRS sie hat (`241305z`) |
| `%V`, `%U`, `%C` | Version, Laufzeit des Cores, Rufzeichen der Bake |
| `%M` | die Rufzeichen, für die in der Mailbox von PaxNet Post liegt, sonst `none` |
| `%(Name)` | die erste Zeile der Datei `Name` im Ordner `Beacons` neben der Einstellungsdatei |
| `%%` | ein Prozentzeichen |

So sendet `text = "%C, %(wetter.txt)"`, was ein anderes Programm in `Beacons/wetter.txt`
schreibt (unter Linux `/var/lib/paxon/Beacons/wetter.txt`, lesbar für das Konto `paxon`). Solange
die Datei fehlt oder ihre erste Zeile leer ist, wird diese Bake nicht gesendet. Namen bestehen aus
Buchstaben, Ziffern, `-`, `_` und `.`; ein anderer Ordner lässt sich nicht angeben. Eine Bake, die
bald fällig ist (ein Zehntel ihres Abstands, höchstens eine halbe Minute), geht mit der nächsten
Aussendung auf ihrem Port hinaus und braucht so keine eigene.

Am Prompt hat der Sysop die eingeschalteten Baken von PaxNet, eine je Zeile, als `Minuten Port Ziel
[Digipeater] :Text` (Port `*` = alle). Bis Paxon NT 4.0.4056 standen sie auch in den Einstellungen
so, im Schlüssel `beacons` des Geräts `node`; der Core übernimmt diese Zeilen bei seinem nächsten
Start.

### Andere Programme

Programme, etwa für APRS, können die Ports des Cores neben PaxNet über TCP benutzen: über KISS
(`[programs.kiss]`) oder wie bei der AGW Packet Engine (`[programs.agwpe]`), dort auch mit
Verbindungen unter eigenen Rufzeichen. Die des Cores und von PaxNet bleiben bei ihnen: Ein Connect
dorthin geht nie an ein Programm. Jeder der beiden Abschnitte hat diese Schlüssel:

| Schlüssel | Bedeutung |
|---|---|
| `on` | `true`: Der Server läuft; Vorgabe `false` |
| `port` | TCP-Port; Vorgabe 8001 für KISS, 8000 für AGWPE |
| `network` | `true`: Auch Programme auf anderen Rechnern erreichen ihn; Vorgabe `false`. Ein Passwort gibt es nicht: Wer den Port erreicht, kann senden |
| `allowed` | mit `network`: nur Programme unter diesen IPv4-Adressen oder in diesen Netzen, etwa `["192.168.1.20", "192.168.2.0/24"]`; ohne Angabe alle. Dieser Rechner selbst immer |
| `radio` | Name des einen Ports, den er anbietet, wie `paxon-core --check` ihn zeigt, oder die ID des Funkports eines Hostmode-TNCs oder von FlexNet; ohne Angabe alle, nummeriert in der Reihenfolge der Geräte, bei KISS ab 0, bei AGWPE ab 1, die von Hostmode-TNCs und FlexNet zuletzt |
| `sent` | `true`: Die Programme bekommen auch, was der Core und andere Programme senden; Vorgabe `false` |

`--status` nennt die verbundenen Programme und ihre Verbindungen. Hostmode-TNCs und FlexNet machen
Layer 2 selbst: Von den Frames, die ein Programm selbst baut, gehen über sie nur UI-Frames mit Text
hinaus.

### Experimente

Der Abschnitt `[experiments]` schaltet ein, was noch erprobt wird und sich ändern oder wieder entfallen kann:

| Schlüssel | Bedeutung |
|---|---|
| `lend_ports` | `true`: Ports werden verliehen (`lent`) und die eines anderen Paxon benutzt (`paxon`); Vorgabe `false`. Ohne den Schlüssel übergeht der Core beides und nennt es im Log und mit `--check`; die nächste Änderung der Einstellungen entfernt es aus der Datei |

### `axudp`

| Schlüssel | Bedeutung |
|---|---|
| `host` | Name oder IPv4-Adresse der Gegenstation; nötig |
| `remote_port`, `local_port` | ihr UDP-Port und der eigene; Vorgabe 10093 |
| `name` | Kurzname, Teil vom Namen des Ports |
| `keepalive` | Sekunden, bis ein leeres Datagramm den Weg durch einen Router offen hält, 0 = nie; Vorgabe 25 |
| `parameters` | Parameter von Layer 2 |

### `axudp_users`

Der Userzugang: Stationen von beliebigen Adressen, ohne Eintrag. PaxNet merkt sich zu jedem Rufzeichen,
von wo es zuletzt gesendet hat, auch über einen Neustart. Geräte `axudp` am selben UDP-Port behalten ihre
Gegenstationen; je UDP-Port gibt es einen Userzugang. Rufzeichen sind dort nicht geprüft, außer mit
`login`: Dann kommt eine Station bis zur Anmeldung mit `LOGIN` nur zum Prompt.

| Schlüssel | Bedeutung |
|---|---|
| `local_port` | eigener UDP-Port, an den die Benutzer senden; Vorgabe 10093 |
| `direct` | `true`: Frames an das Rufzeichen eines anderen Benutzers gehen auch direkt an ihn; Vorgabe `false`: Die Benutzer hören nur PaxNet |
| `login` | `true`: Benutzer melden sich am Prompt mit `LOGIN` an; vorher keine Connects weiter, kein Digipeating, kein Convers, keine Mailbox; Vorgabe `false` |
| `users` | wer sich anmelden kann, je ein Eintrag: Rufzeichen ohne SSID und ein Passwort mit mindestens 20 Zeichen, z. B. `["DL1ABC k7m2x9…"]` |
| `name` | Kurzname, Teil vom Namen des Ports; ohne ihn heißt er `AXUDP10093 users` |
| `parameters` | Parameter von Layer 2 |

### `axip`

| Schlüssel | Bedeutung |
|---|---|
| `host` | Name oder IPv4-Adresse der Gegenstation; nötig |
| `name` | Kurzname |
| `keepalive` | wie bei `axudp`; Vorgabe 0 |
| `parameters` | Parameter von Layer 2 |

### `ipkiss`

Ein TNC4e im Netzwerk, für jeden seiner Funkports ein Gerät.

| Schlüssel | Bedeutung |
|---|---|
| `host` | Name oder IPv4-Adresse des Funkports; nötig |
| `name` | Kurzname |
| `axip` | AXIP statt AXUDP, je nachdem, wie `ipkiss` auf dem TNC gestartet wurde; Vorgabe `false` |
| `remote_port`, `local_port` | UDP-Port des TNC und der eigene, an den es sendet (AXUDP); Vorgabe 93 |
| `crc` | das TNC sendet Prüfsummen; `false` bei `ipkiss -c`; Vorgabe `true` |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | wie bei `kiss`; Vorgabe 25, 63, 10, 0, `false` |
| `parameters` | Parameter von Layer 2 |

### `sixpack`, `kiss`, `srp`

Gibt es für das TNC 6PACK-Firmware, nimm `sixpack` statt `kiss`: Damit meldet das TNC DCD und
Sendezustand in Echtzeit, und der Core erkennt, ob es antwortet.

| Schlüssel | Bedeutung |
|---|---|
| `port` | serieller Port; nötig |
| `name` | Kurzname |
| `baudrate` | zwischen Rechner und TNC; Vorgabe 9600 |
| `rts_cts` | Hardware-Handshake; Vorgabe `false` |
| `kiss_port` | Port eines TNC mit mehreren, 0 bis 15 (6PACK: das TNC im Ring, SRP: der Port des Rings); Vorgabe 0 |
| `tx_delay` | vom Tasten bis zu den Daten; Vorgabe 25, `--setup-paxnet` schlägt bei 6PACK 15 vor |
| `persistence` | Chance, auf freiem Kanal zu senden, 0 bis 255; Vorgabe 63 |
| `slot_time` | Pause zwischen zwei Blicken auf den Kanal; Vorgabe 10 |
| `tx_tail` | immer 0, ein anderer Wert hat keine Wirkung |
| `full_duplex` | senden, ohne auf freien Kanal zu warten; Vorgabe `false` |
| `send_params` | diese Werte an das TNC senden (KISS); Vorgabe `true` |
| `kiss_checksum` | `"none"`, `"smack"` oder `"rmnc"`; Vorgabe `"none"` |
| `kiss_ack` | das TNC meldet, wann jeder Frame ausgesendet ist (ACKMODE); nicht zusammen mit einer Prüfsumme; Vorgabe `false` |
| `kiss_init` | Zeilen, die das TNC in KISS schalten, `^` für Steuerzeichen; leer: Es ist schon in KISS |
| `kiss_leave` | KISS am Ende verlassen; Vorgabe `false` |
| `kiss_exit` | Zeilen für das TNC danach |
| `parameters` | Parameter von Layer 2 |

### `direwolf`

| Schlüssel | Bedeutung |
|---|---|
| `host`, `port` | Rechner und KISS-TCP-Port; Vorgabe `"localhost"` und 8001 |
| `name` | Kurzname |
| `kiss_port` | Funkkanal von Direwolf; Vorgabe 0 |
| `send_params` | die Zeiten unten senden, statt der von Direwolf; Vorgabe `false` |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | wie bei `kiss`; Vorgabe 30, 63, 10, 0, `false` |
| `start` | Direwolf starten, wenn es nicht läuft; Vorgabe `false` |
| `program`, `config_file` | was dann gestartet wird; Vorgabe `"direwolf"` mit seiner eigenen Konfiguration |
| `parameters` | Parameter von Layer 2 |

### `agwpe`

| Schlüssel | Bedeutung |
|---|---|
| `host`, `port` | Rechner und TCP-Port des Servers; Vorgabe `"localhost"` und 8000 |
| `name` | Kurzname |
| `radio_port` | Funkport des Servers, ab 1; Vorgabe 1 |
| `user`, `password` | Anmeldung, wenn der Server eine verlangt |
| `parameters` | Parameter von Layer 2 |

### `paxon`

Der Funkport, den ein Paxon auf einem anderen Rechner verleiht (dort `lent = true`); auf beiden ist
`lend_ports = true` nötig ([Experimente](#experimente)):

| Schlüssel | Bedeutung |
|---|---|
| `access` | Zugangszeile des anderen Paxon (dort `paxon-core --add-client NAME`); sie enthält den Schlüssel |
| `address` | seine Adresse, `"192.0.2.34"` oder `"shack:7040"`; nötig, wenn die Zugangszeile ohne Relay entstand, und geht der Adresse darin vor |
| `port` | der Port dort, wie ihn `paxon-core --check` nennt, zum Beispiel `"KISS:COM3:0"` |
| `name` | Kurzname |
| `parameters` | Parameter von Layer 2 |

### `soundmodem`

| Schlüssel | Bedeutung |
|---|---|
| `input`, `output` | Aufnahme- und Wiedergabegerät, wie das System sie nennt; leer: die Standardgeräte |
| `name` | Kurzname |
| `input_channel`, `output_channel` | `"left"` oder `"right"`; Vorgabe links, bei der Wiedergabe beide |
| `baudrate` | 1200 oder 9600, für Robust Packet 200 (R300) oder 600 (R600); Vorgabe 1200 |
| `fec` | `"none"`, `"fx25"`, `"il2p"` oder `"il2p_crc"`; Vorgabe `"none"` |
| `ptt` | `"none"` (VOX), `"rts"`, `"dtr"` oder `"cm108"`; Vorgabe `"none"` |
| `ptt_port` | serieller Port oder CM108-Gerät dafür |
| `gpio` | Pin des CM108, 1 bis 8; Vorgabe 3 |
| `civ` | Tasten über Icoms CI-V, `{ address = 164, own = 224, baudrate = 19200 }` |
| `level` | Sendepegel in Prozent; Vorgabe 50 |
| `tx_delay`, `persistence`, `slot_time`, `tx_tail`, `full_duplex` | wie bei `kiss`; Vorgabe 30, 63, 10, 0, `false` |
| `emphasis` | bei 1200 Bit/s: 2200 Hz lauter als 1200 Hz senden, in dB, -12 bis 12; Vorgabe 0 |
| `number` | unterscheidet Soundmodems mit demselben Aufnahmegerät; Vorgabe 0 |
| `parameters` | Parameter von Layer 2 |

### `aatis`

| Schlüssel | Bedeutung |
|---|---|
| `port` | das Modem; leer: das erste gefundene |
| `name` | Kurzname |
| `baudrate` | Betriebsart: 1200, 4800, 9600, 9612 oder 1296; Vorgabe 9600 |
| `tx_delay`, `persistence`, `slot_time`, `full_duplex` | wie bei `kiss` |
| `parameters` | Parameter von Layer 2 |

### `tnc7multi`

Der TNC7multi mit dem Schalter auf 1 (FlexNet).

| Schlüssel | Bedeutung |
|---|---|
| `port` | serieller Port; nötig |
| `name` | Kurzname |
| `baudrate` | zwischen Rechner und TNC; Vorgabe 460800 (USB mit TOS 1.22; davor 115200, an RS232 38400) |
| `rate` | auf Funk, 1200 bis 115200; Vorgabe 9600, mehr braucht ein Zusatzmodem |
| `modulation` | Ausgangsspannung in mV Spitze-Spitze, 100 bis 2200; Vorgabe 1000 |
| `tx_filter` | Sendefilter (TxFIR), 0 bis 15; Vorgabe 0 |
| `mute` | Empfänger nach dem Senden stumm (RxMuteD) in ms, 0 bis 255; Vorgabe 0 |
| `tx_delay`, `persistence`, `slot_time` | wie bei `kiss`, `tx_delay` höchstens 51; Vorgabe 15, 63, 10 |
| `full_duplex` | senden, ohne auf einen freien Kanal zu warten; Vorgabe `false` |
| `parameters` | Parameter von Layer 2 |

### `pr430`

| Schlüssel | Bedeutung |
|---|---|
| `port` | serieller Port; nötig |
| `name` | Kurzname |
| `frequency`, `shift` | in Hz; 0 lässt die Frequenz, wie sie ist |
| `mode` | 0 unverändert, 1 FSK 9600, 2 AFSK 1200; Vorgabe 0 |
| `power` | 0 unverändert, 1 klein, 2 mittel, 3 groß; Vorgabe 0 |
| `tx_delay`, `persistence`, `slot_time` | wie bei `kiss`; Vorgabe 6, 63, 10 |
| `parameters` | Parameter von Layer 2 |

`parameters` enthält die Layer-2-Parameter der TheFirmware, einen je Zeile; lass es weg, wenn du nichts
Bestimmtes ändern willst.

### Hostmode-TNCs und FlexNet

Ein TNC im Hostmode (`hostmode_serial`) und FlexNet (`flexnet`) haben ihren eigenen Layer 2. PaxNet
nutzt sie nur als Zugang: Stationen connecten es dort, und vom Prompt aus erreichen sie Stationen auf dem
Kanal. Nachbarn (außer `LOCAL`), Digipeating, `FIND` und `PING` gibt es dort nicht. PaxNet arbeitet auf den
Kanälen, die in `link_ports` stehen:

| ID | Kanal |
|---|---|
| `HM3` | TNC2 an `COM3`; `HM30` bei einem PTC-IIe |
| `HM31`, `HM32` | Port 1 und 2 eines TNC3 oder PTC an `COM3`; `HM31` beim Packet-Port eines SCS DR-7x00 oder DR-9400 |
| `HM/dev/ttyUSB01` | Port 1 an `/dev/ttyUSB0` |
| `FLEX01` | Kanal 1 von FlexNet |

Jedes Rufzeichen von PaxNet belegt einen Kanal des Hostmode-TNCs, nach denen von Paxon: Setze `ssid_low`
und `ssid_high` auf nicht mehr, als der TNC hat. Nach außen ruft PaxNet mit dem Rufzeichen des Benutzers
und umgekehrter SSID (15 minus SSID). Mit einem echten TNC oder FlexNet ist das noch nicht erprobt.

## 10. Wenn etwas nicht geht

`sudo paxon-core --status` zeigt, was gerade nicht geht, `journalctl -u paxon-core -n 50`, was
geschehen ist: Der Core nennt beim Start, was an den Einstellungen nicht
stimmt, und jeden Port, der nicht geht. Den Fehler eines Ports schreibt er einmal, nicht bei jedem
Versuch.

`sudo paxon-core --check --ports` prüft die Ports, während der Core läuft, ohne zu senden: ob der TNC
antwortet, Pegel, dauernd belegter Kanal, beschädigte Frames, gehörte Stationen und Sendedauer, je mit
Abhilfe. Die Exit-Codes sind die von `--status`.

| Was du siehst | Was es ist |
|---|---|
| `the core does not start without its settings` | die Datei lässt sich nicht lesen; die Zeile steht darüber. Berichtige sie mit `sudo paxon-core --edit`: Der Dienst versucht es alle 5 bis 30 Sekunden wieder und startet dann von selbst |
| `Permission denied` bei `paxon.toml` | `sudo chown paxon:paxon /var/lib/paxon/paxon.toml` |
| `settings: ... no setting of this name` | ein vertippter Schlüssel; was er setzen sollte, hat die Vorgabe |
| `settings: ... cannot be read and is left out` | eine Zeile von PaxNet mit einem Fehler darin; die anderen gelten |
| `port 1 (...): does not work: ...` | das TNC fehlt oder der Port ist belegt; es wird weiter versucht und geht, sobald es da ist |
| kein Recht, den seriellen Port zu öffnen | das Konto ist nicht in der Gruppe des Ports: `ls -l` auf den Port nennt sie, `sudo usermod -aG <gruppe> paxon` nimmt das Konto auf, dann den Dienst neu starten |
| der Port ist bereit, niemand hört PaxNet | die Baudrate zwischen Rechner und TNC, das TNC nicht in KISS, `tx_delay` zu kurz |
| IPKISS ist bereit, es kommt nichts an | es ist auch ohne Antwort des TNC bereit: Adresse, Ziel im TNC, Firewall, `axip` und `crc` passend zum Start von `ipkiss` |
| AXUDP ist bereit, der Nachbar bleibt weg | der UDP-Port in Firewall oder Router, oder die Gegenseite hat diesen Rechner nicht eingetragen |
| der Nachbar kommt nicht hoch | er braucht PaxNet auch als seinen Nachbarn, mit richtigem Rufzeichen und Protokoll |
| niemand kommt als Sysop hinein | `sysop_password` hat weniger als 20 Zeichen |

Ein Programm, das den Rechner überwacht, nimmt den Exit-Code von `paxon-core --status`: 0 alles in
Ordnung, 1 ein Port, ein Server für andere Programme oder PaxNet geht nicht, 2 es läuft kein Core,
passend zu Nagios. (Ein Nachbar, der
weg ist, gilt nicht als Fehler.) `--status --json` gibt alles für Programme aus: `ok`, `ports` mit
ihrem `state` (`ready`, `starting`, `error`, `off`), `programs` (die Server für andere Programme) und `paxnet` mit `neighbours`, `destinations` und
`visitors`. Zeiten sind Sekunden, die der Links und die Kosten Zehntelsekunden. Eine Datei
`/etc/cron.d/paxnet` mit dieser Zeile schickt eine Mail, wenn etwas nicht stimmt:

```
*/10 * * * * root paxon-core --status --system > /run/paxnet.txt 2>&1 || cat /run/paxnet.txt
```

`sudo paxon-core --system --diagnosis problem.zip` sammelt die Protokolle und die Einstellungen ohne
Passwörter für eine [Problemmeldung](https://github.com/udvlp/Paxon-NT/issues); Rufzeichen und
Adressen stehen darin.
