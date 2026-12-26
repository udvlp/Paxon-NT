Paxon benutzt die Funkkanäle einer PC/FlexNet-Installation (FlexNet32 von DK7WJ) unter Windows. Layer 2 läuft in FlexNet; andere
FlexNet-Anwendungen können parallel arbeiten.

Eine Neuinstallation von FlexNet lohnt sich für Paxon in der Regel nicht, da Paxon die meisten Modems und TNCs
[direkt](page:choose-device#have) ansteuert.

## Geeignete Geräte {#hardware}

Alle Geräte mit einem Treiber für FlexNet32. Sinnvoll ist das für Modems, die Paxon nicht direkt unterstützt:

| Gerät | FlexNet-Treiber |
|---|---|
| BayCom-Modem an der seriellen Schnittstelle, 1200 Baud | `SER12` |
| BayCom-Modem an der Parallelschnittstelle, 9600 Baud | `PAR96` |
| USCC-Karte und EPP-Adapter von BayCom | `USCC`, `EPP` |
| YAM-Modem | `YAM` |

Diese Treiber greifen direkt auf die Hardware zu und laufen mit USB-Adaptern meist nicht. Ob sie unter aktuellem Windows noch
funktionieren, ist im Einzelfall zu prüfen.

## Voraussetzungen {#needs}

- Windows; unter Linux und macOS ist die Geräteart nicht verfügbar,
- FlexNet32 mit mindestens einem eingerichteten Kanal. Es ist nicht Bestandteil von Paxon.

## Einrichten {#setup}

1. Prüfe in FlexNet, ob die Kanäle arbeiten.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `PC/FlexNet`.
3. Klicke auf **OK** und dann auf **Übernehmen**.
4. Bestätige die Abfrage der Benutzerkontensteuerung für `paxon-flexnet.exe`.

Der FlexNet-Kernel lässt sich nur mit Administratorrechten laden. Sie erhält ausschließlich das Hilfsprogramm, nicht Paxon.

## Prüfen {#check}

Die **Eigenschaften** zeigen die FlexNet-Version und unter **Kanäle** die Funkkanäle, die auch der Dialog **Verbinden** anbietet.

Betreibt FlexNet eigene Links zu Digipeatern, übernimmt es das Routing zu entfernten Zielen. Wähle dafür den Kanal ohne Nummer.

## Einstellungen {#settings}

Bis auf die [Bezeichnung](page:devices#name) werden alle Parameter in FlexNet eingestellt. Die Seite **AX.25** entfällt, der [Link-Inspektor](page:ax25#inspector) zeigt nur einen
Teil der Werte.

## Fehlersuche {#trouble}

»DLL nicht gefunden«
:   `flxapi32.dll` fehlt im FlexNet-Ordner. Installiere FlexNet neu, oder setz die Umgebungsvariable `flexnet` auf seinen Ordner und
    starte Paxon neu.

»FlexNet braucht Administratorrechte; die Abfrage wurde abgelehnt«
:   Schalte das Gerät unter **Geräte** aus, klicke auf **Übernehmen**, schalte es wieder ein und klicke erneut auf **Übernehmen**.

»FlexNet-Hilfsprogramm nicht gefunden«
:   `paxon-flexnet.exe` fehlt im Programmordner. Installiere Paxon neu.

»FlexNet ist nur unter Windows verfügbar«
:   Verwende eine der [anderen Gerätearten](page:choose-device#have).

Die Liste **Kanäle** ist leer
:   In FlexNet ist kein Kanal eingerichtet.
