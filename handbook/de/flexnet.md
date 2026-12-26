PC/FlexNet ist ein Programm von DK7WJ für Windows, das Packet Radio im Hintergrund macht. Läuft es auf deinem Rechner,
benutzt Paxon seine Funkkanäle, und andere Programme können das zugleich.

Hast du noch kein FlexNet, brauchst du es für Paxon nicht: Fast alles, was es ansteuert, kann Paxon
[selbst](page:choose-device#have).

## Geeignete Geräte {#hardware}

Alles, wofür es einen Treiber für FlexNet32 gibt. Lohnend ist das für Modems, die Paxon selbst nicht ansteuert:

| Gerät | Treiber in FlexNet |
|---|---|
| BayCom-Modem an der seriellen Schnittstelle, 1200 Baud | `SER12` |
| BayCom-Modem am Druckeranschluss, 9600 Baud | `PAR96` |
| USCC-Karte und EPP-Adapter von BayCom | `USCC`, `EPP` |
| YAM-Modem | `YAM` |

Diese Modems brauchen echte Anschlüsse; an einem USB-Adapter laufen die meisten nicht. Ob ihr Treiber auf einem heutigen
Windows noch geht, musst du ausprobieren.

## Was du brauchst {#needs}

- Windows. Unter Linux und macOS gibt es das Gerät nicht.
- FlexNet32, installiert und mit mindestens einem Kanal eingerichtet. Es ist kein Teil von Paxon.

## Anlegen in Paxon {#setup}

1. Prüf in FlexNet selbst, ob deine Kanäle laufen.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `PC/FlexNet`.
3. Klicke auf **OK** und dann auf **Übernehmen**. Einstellen kannst du nichts.
4. Fragt Windows, ob `paxon-flexnet.exe` Änderungen vornehmen darf, sag ja.

FlexNet lässt sich nur mit Administratorrechten laden. Die bekommt das kleine Hilfsprogramm, Paxon selbst läuft ohne sie.

## Prüfen {#check}

Öffne die **Eigenschaften** des Geräts noch einmal: Oben steht die Version von FlexNet, unter **Kanäle** stehen seine
Funkkanäle. Dieselben Kanäle bietet der Dialog **Verbinden** an.

Hat FlexNet selbst Verbindungen zu Digipeatern, findet es die Wege zu fernen Stationen allein. Wähl dazu den Kanal ohne
Nummer.

## Einstellungen {#settings}

TXDELAY, Baudraten und alles andere stellst du in FlexNet ein, nicht in Paxon. Auch die Seite **AX.25** fehlt hier, und der
[Link-Inspektor](page:ax25#inspector) zeigt nur einen Teil der Werte.

## Es klappt nicht? {#trouble}

»DLL nicht gefunden«
:   Paxon sucht `flxapi32.dll` dort, wo FlexNet installiert ist. Installier FlexNet neu, oder setz die Umgebungsvariable
    `flexnet` auf seinen Ordner und starte Paxon neu.

»FlexNet braucht Administratorrechte; die Abfrage wurde abgelehnt«
:   Du hast die Frage von Windows verneint. Nimm bei **Geräte** den Haken vor FlexNet weg, klicke auf **Übernehmen**, setz
    ihn wieder und klicke noch einmal auf **Übernehmen**.

»FlexNet-Hilfsprogramm nicht gefunden«
:   Neben Paxon fehlt `paxon-flexnet.exe`. Installier Paxon neu.

»FlexNet ist nur unter Windows verfügbar«
:   Richte dein TNC oder Funkgerät hier mit einem der [anderen Geräte](page:choose-device#have) ein.

Die Liste **Kanäle** ist leer
:   In FlexNet ist kein Kanal eingerichtet.
