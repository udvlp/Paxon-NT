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

* **Version:** 4.0.4073 (setzt Paxon 3.20 fort)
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

Das [Handbuch](https://paxon.app/hb/de/index) beschreibt jede davon ausführlich.

**Verbindungen**

* [Mehrere gleichzeitige Verbindungen](https://paxon.app/hb/de/connecting), jede mit eigenem Kanal, über
  alle Geräte zugleich, unter mehreren eigenen Rufzeichen mit SSIDs
* [Stationsdatenbank](https://paxon.app/hb/de/stations) mit Notizen und Texten je Station,
  [Passwörter](https://paxon.app/hb/de/passwords) mit automatischer Antwort
* [Monitor](https://paxon.app/hb/de/monitor) mit Filter, lesbaren NET/ROM-, FlexNet- und APRS-Frames und
  einer Aufzeichnung für Wireshark
* [Gehörte Stationen](https://paxon.app/hb/de/heard-follow) mit Weg und Pegel; Verbindungen anderer
  lassen sich als Gespräch mitlesen
* [Baken](https://paxon.app/hb/de/beacon-aprs), einmalig oder wiederholt, auch als APRS-Position
* [Fernsteuerbefehle](https://paxon.app/hb/de/remote-commands) für andere Stationen, mit
  Sysop-Anmeldung, und [Texte](https://paxon.app/hb/de/texts) für Begrüßung, Info und Abwesenheit
* [Latin-1 und UTF-8](https://paxon.app/hb/de/reading-writing), beim Empfang erkannt, und Kompression des
  Textes einer Verbindung
* [KISS- und AGWPE-Server](https://paxon.app/hb/de/other-programs): Andere Programme, etwa für APRS,
  benutzen die Geräte von Paxon
* [Skripte und KI-Agenten](https://paxon.app/hb/de/scripts) bedienen das laufende Paxon: `paxon-core --api`
  mit einer JSON-Zeile je Aufruf, `--mcp` als Server des Model Context Protocol

**Dateiübertragung und PGP**

* [Senden](https://paxon.app/hb/de/send-files) mit AutoBIN, DIDADIT, YAPP, 7Plus, GoText oder als Text:
  Warteschlange, Teilen, ZIP, verkleinerte Bilder, Drag-and-drop
* [Empfangen](https://paxon.app/hb/de/receive-files) mit Wiederaufnahme, und
  [7Plus](https://paxon.app/hb/de/seven-plus) mit Dekodieren, Reparatur und Korrekturdateien
* [PGP-Signaturen](https://paxon.app/hb/de/pgp) von Texten mit GnuPG

**Geräte**

| Gerät | |
|---|---|
| [Soundmodem](https://paxon.app/hb/de/soundmodem) | die Soundkarte als Modem: AFSK 1200, G3RUH 9600, FX.25, IL2P, Robust Packet; PTT über RTS/DTR, CM108 oder CI-V |
| [6PACK](https://paxon.app/hb/de/sixpack), [KISS seriell](https://paxon.app/hb/de/kiss) | TNCs an einer seriellen Schnittstelle, auch mit mehreren Ports oder im Ring |
| [Hostmode](https://paxon.app/hb/de/hostmode) | TNCs mit TheFirmware und andere WA8DED-kompatible |
| [SCS PACTOR/PR](https://paxon.app/hb/de/pactor) | die PACTOR-Modems von SCS (DR-9400, DR-7x00, PTC-II), PACTOR und Packet, seriell oder im Netzwerk (die DR-Modems noch nicht erprobt) |
| [AXUDP](https://paxon.app/hb/de/axudp), [AXIP](https://paxon.app/hb/de/axip) | AX.25 über Internet oder HAMNET, ohne TNC |
| [AXUDP-Userzugang](https://paxon.app/hb/de/axudp-users) | Benutzer des eigenen Digipeaters von beliebigen Adressen, ohne sie einzutragen |
| [AATiS-Modems](https://paxon.app/hb/de/aatis) | AS296 und AS607 am USB, ohne Treiber |
| [PR430](https://paxon.app/hb/de/pr430) | der 70-cm-Transceiver, und das Quansheng UV-K5 V3 mit 6PACK-Firmware |
| [TNC7multi](https://paxon.app/hb/de/tnc7multi) | in der Stellung für FlexNet, Paxon stellt sein Modem ein |
| [KISS über TCP](https://paxon.app/hb/de/direwolf) | Dire Wolf und andere Programme, TNCs an einem Netzwerkadapter |
| [AGWPE](https://paxon.app/hb/de/agwpe) | die AGW Packet Engine und Programme mit ihrer Schnittstelle (noch nicht mit einem echten Server erprobt) |
| [SRP](https://paxon.app/hb/de/srp), [IPKISS](https://paxon.app/hb/de/ipkiss) | TNCs im Ring mit TRKISS, ein TNC4e im Netz |
| [PC/FlexNet](https://paxon.app/hb/de/flexnet) | über `flxapi32.dll` (nur Windows) |

[AX.25](https://paxon.app/hb/de/ax25) Layer 2 läuft in Paxon NT, außer bei Hostmode und FlexNet: mit dem
Verhalten der TheFirmware 2.7b, dazu AX.25 2.2 (Modulo 128, XID, SREJ beim Empfang).

**[PaxNet](https://paxon.app/hb/de/paxnet-overview)**

* Ein Knoten (Digipeater) mit Prompt, gehörten Stationen, Baken und Sysop-Anmeldung, über alle
  Funkkanäle, bei Hostmode-TNCs und PC/FlexNet [nur als Zugang](https://paxon.app/hb/de/paxnet-ports#access)
* [Links](https://paxon.app/hb/de/paxnet-neighbours) zu anderen Knoten mit FlexNet und NET/ROM (INP3),
  erprobt mit (X)NET, LinBPQ und FlexNet32; DAMA-Master
* [Convers](https://paxon.app/hb/de/convers) mit dem Protokoll von ppconvers, mit Partnern über Funk oder TCP
* Eine lokale [Mailbox](https://paxon.app/hb/de/paxnet-mailbox), bedient wie DieBox
* [Ohne Desktop](https://paxon.app/hb/de/paxnet-headless), etwa auf einem Raspberry Pi:
  [PAXNET.de.md](PAXNET.de.md) führt vom Paket zum laufenden Knoten

**Benutzeroberfläche**

* Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch
* [Farben, Schriften, Klänge und Benachrichtigungen](https://paxon.app/hb/de/look-sound) des Systems
* Das Fenster arbeitet auch mit einem [Paxon auf einem anderen Rechner](https://paxon.app/hb/de/remote-overview),
  im lokalen Netz oder über ein Relay
* [Sicherung](https://paxon.app/hb/de/backup) von Einstellungen und Daten in einer Datei

## Neue Versionen und Datenschutz

Paxon NT sendet nichts irgendwohin außer über die Funkkanäle und zu den Rechnern, die du einrichtest, mit einer
Ausnahme, über die du entscheidest: der Suche nach neuen Versionen. Von sich aus fragt es GitHub nur nach deiner
Zustimmung nach dem neuesten Release, bei jedem Start und jede Stunde; GitHub sieht deine IP-Adresse und die
Programmversion. Heruntergeladen wird eine neue Version erst, wenn du zustimmst, installiert nur bei passender
Prüfsumme. Was gesendet wird und wie jedes Paket aktualisiert wird, steht im Handbuch unter
[Aktualisierungen](https://paxon.app/hb/de/updates). Info › Handbuch und F1 in einem Dialog öffnen eine Seite des
Handbuchs im Browser.

---

## Voraussetzungen zur Laufzeit

* Windows 10/11 (x64), Windows 7 SP1 oder neuer (32-Bit-Ausgabe), macOS 11 oder neuer, oder Linux mit
  X11 oder Wayland
* Linux: ALSA für den Ton; Dateidialoge über xdg-desktop-portal oder zenity; `pkexec` (polkit), um neue
  Versionen der .deb-, .rpm- und Arch-Pakete aus dem Fenster zu installieren
* Ein Gerät: eine Soundkarte mit Funkinterface, ein TNC, eines der Modems oben oder eine
  AXUDP-Gegenstation ([welches](https://paxon.app/hb/de/choose-device))
* Für [AXIP](https://paxon.app/hb/de/axip) das Recht, Raw Sockets zu öffnen
* Für [PGP](https://paxon.app/hb/de/pgp): GnuPG 2

FlexNet und GnuPG sind eigenständige Programme ihrer jeweiligen Autoren. Sie sind nicht Teil dieses
Repositorys.

Einstellungen und Daten sind Dateien im Ordner des Benutzers, nicht in der Registry; eine installierte
Delphi-Version bleibt, wie sie ist, und ihre Einstellungen werden beim ersten Start
[übernommen](https://paxon.app/hb/de/from-paxon3). Dateien, Ordner und Optionen der Befehlszeile stehen in der
[Referenz](https://paxon.app/hb/de/reference) des Handbuchs; die des Cores listen auch
`paxon-core --help` und `man paxon-core`.

### Fenster und Core

Jedes Paket enthält zwei Programme: das Fenster `paxon` und den Core `paxon-core` (Funkkanäle, Verbindungen,
Übertragungen; ohne Fenster). Das Fenster startet den Core neben sich und spricht mit ihm über einen WebSocket
auf diesem Rechner; ohne `paxon-core` läuft es nicht. Der Core kann auch für sich laufen:

* [Ohne Fenster](https://paxon.app/hb/de/without-window), als Dienst des Benutzers oder des Rechners
  (Windows-Dienst, systemd, LaunchAgent)
* Für Fenster auf anderen Rechnern, im [lokalen Netz](https://paxon.app/hb/de/lan) oder hinter NAT
  [über ein Relay](https://paxon.app/hb/de/relay)
* Für das [Fenster im Desktop-Browser](https://paxon.app/hb/de/browser), ohne Installation, über ein Relay
* Auf einem [Server oder Raspberry Pi](https://paxon.app/hb/de/server) ohne Desktop: das Paket
  `paxon-core` allein, eingerichtet über die Befehlszeile

### Relay (selbst betreiben)

Über `paxon-relay` erreicht ein Fenster einen Core hinter NAT: Beide verbinden sich nach außen mit dem Relay, das
ihre Ende-zu-Ende verschlüsselten Bytes durchreicht und nichts aufbewahrt. Es hat eine eigene Version und eigene
Releases (Tags `relay-v<version>`) mit Archiven für Linux auf x86_64 und aarch64 und gehört nicht zu den Paketen
des Programms. Das Handbuch ([Eigenes Relay](https://paxon.app/hb/de/own-relay)) und
[packaging/relay/README.md](packaging/relay/README.md) beschreiben die Installation hinter einem Reverse-Proxy
mit TLS.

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
| `crates/paxon-web` | Das Fenster für Desktop-Browser (WebAssembly); die Seite darum ist `packaging/web` |
| `crates/paxon-dev` | Entwicklerwerkzeug (Bilder der Formulare, Selbsttests); wird nicht ausgeliefert |
| `crates/proto` | Protokoll zwischen Core und Fenstern: mit Noise verschlüsselte WebSocket-Nachrichten (auch für WebAssembly) |
| `crates/proto-ts` | Die TypeScript-Typen der Protokolle, erzeugt aus dem Rust-Quelltext (für die App Paxon Remote); wird nicht ausgeliefert |
| `crates/paxon-relay` | Der Relay-Server (eigene Version und eigene Releases) |
| `crates/widgets` | Eigene Widget-Schicht: Framebuffer, Zeichnen, Schriften, Fenster, Windows-11-Optik |
| `crates/paxcore` | Kanäle, Verbindungen und ihre Textströme, das Journal der Konsolen |
| `crates/ax25` | AX.25-Layer 2 (reine Logik, ohne Uhr und I/O) |
| `crates/convers` | Der Convers von PaxNet: Benutzer, Kanäle und das Protokoll zwischen den Servern (reine Logik, ohne I/O) |
| `crates/mailbox` | Die Mailbox von PaxNet: ihre Befehle, Nachrichten und Rubriken (reine Logik, ohne I/O) |
| `crates/node` | PaxNet, der Knoten: Verbindungen durch ihn, sein Prompt, Baken, FlexNet und NET/ROM (reine Logik, ohne I/O) |
| `crates/devices` | AXUDP, AXIP, KISS-, 6PACK-, SRP- und IPKISS-TNCs, AATiS-USB-Modems, TNC7multi, PR430, Direwolf, AGWPE, Soundmodem, Hostmode, FlexNet |
| `crates/soundmodem` | AFSK- und G3RUH-Modulator und -Demodulator mit HDLC, FX.25 und IL2P, Robust Packet (reine Logik, ohne I/O) |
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
| `crates/portable` | Uhrzeit, Dateien und Threads für das Fenster, auch im Browser |
| `crates/i18n` | Die Texte auf Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch und Niederländisch (`texts/de.toml`, `en.toml`, `fr.toml`, `es.toml`, `it.toml`, `pt.toml`, `nl.toml`) |
| `crates/update` | Die Suche nach neuen Versionen bei GitHub, ihr Download und ihre Installation |

Das Handbuch liegt in `handbook/`: eine Markdown-Datei je Seite in den sieben Sprachen des
Programms, `toc.json` mit Reihenfolge und Adressen und die Zeichnungen. Deutsch und Englisch entstehen
zusammen, die übrigen sind aus der deutschen Seite übersetzt (`translated.txt`: aus welchem Stand). paxon.app zeigt es an; die Bilder der
Fenster darin zeichnet das Programm selbst. Die Regeln dafür stehen in
[`handbook/README.md`](handbook/README.md) (englisch).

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
`[workspace.package]`, MAJOR.MINOR.BUILD, derzeit 4.0.4073); `crates/paxon-base/src/version.rs` und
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
der `Cargo.toml` im Wurzelverzeichnis (4.0.4073); nur die Windows-Programme tragen die vierteilige
Dateiversion (4.0.0.4073).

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
im [Handbuch](https://paxon.app/hb/de/server#other-systems). Ein laufendes Fenster oder ein laufender
Core wird für die Installation von selbst beendet, Einstellungen und Links bleiben erhalten (`paxon-core --close-running`);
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
`<release>` VERSION.BUILD ist. Das AppImage enthält sie, und der
[AppImage-Katalog](https://appimage.github.io) nimmt Beschreibung und Screenshot daraus.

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
(die Version in `Cargo.toml`, derzeit `v4.0.4073`) wartet auf den CI-Lauf desselben Commits auf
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

Copyright 1996–2027 Ulf Haueisen, DG1FAZ, <ulf@paxon.app>
