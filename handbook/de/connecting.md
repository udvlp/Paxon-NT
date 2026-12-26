Mehrere Verbindungen, Wege über Digipeater, Wahl von Funkkanal und SSID sowie das Verhalten beim Beenden.

## Kanäle {#channels}

Jede Verbindung belegt einen *Kanal* der Leiste unter dem Eingabebereich. `F1` bis `F10` wählen die Kanäle 1 bis 10, mit
`Umschalt` 11 bis 20, mit `Strg` 21 bis 30.

Ein gelbes Blatt kennzeichnet ungelesenen Text. Der Text eines Kanals bleibt nach dem Verbindungsabbau erhalten.

Vorgegeben sind acht Kanäle, möglich sind 40: **Extras › Einstellungen › Allgemein**, Feld **Kanäle**. **Zeilen** legt fest, wie
viel Text je Kanal gespeichert wird.

## Station und Weg {#path}

Im Dialog **Verbinden** steht unter **Station** zuerst das Ziel, dahinter der Digipeaterpfad:

| Eingabe | Bedeutung |
|---|---|
| `DB0XYZ` | direkt |
| `DB0ABC DB0XYZ` | `DB0ABC` über `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | über `DB0XYZ`, dann `DB0ABC` |

Die Digipeater stehen in der Reihenfolge, in der der Frame sie durchläuft. Zulässig sind bis zu acht; `via` darf dazwischen
stehen.

![Ein Weg über einen Digipeater und einer durch das Netz der Digipeater](drawing:path)

Beim Digipeating über den Pfad wird Ende zu Ende quittiert: Geht ein Frame auf einem Abschnitt verloren, wiederholt ihn der
Absender über den ganzen Weg. Digipeater mit Netzfunktion (FlexNet, NET/ROM, (X)NET, BPQ) sichern jeden Abschnitt einzeln.
Verbinde dich dort mit dem nächstgelegenen Digipeater und setze die Verbindung mit `c DB0ABC` fort.

Die Liste des Feldes enthält die zuletzt gerufenen Stationen samt Funkkanal.

## Funkkanal {#ports}

Unter **Kanäle** listet der Dialog alle bereiten [Geräte](page:devices). In diesem Handbuch heißen sie *Funkkanäle*, zur
Unterscheidung von den Kanälen der Leiste. Mit der Tastatur wählen `F1` bis `F12`.

![Der Dialog »Verbinden«](scene:connect)

## Eigenes Rufzeichen und SSID {#my-call}

**Eigenes Rufzeichen** enthält alle Rufzeichen mit ihren freigegebenen SSIDs. Verbindungen zur selben Gegenstation auf demselben
Funkkanal unterscheiden sich nur durch das eigene Rufzeichen; Paxon schlägt deshalb eine freie SSID vor.

## Verbindungsabbau {#disconnect}

**Verbindung › Trennen** sendet `DISC` und wartet auf die Bestätigung (**Trenne...**). Nochmaliges **Trennen** gibt den Kanal
sofort frei.

Antwortet die Gegenstation nicht mehr, meldet Paxon nach Ablauf der Versuche »Verbindungsfehler« und gibt den Kanal frei. Anzahl
und Mindestdauer stehen unter den [AX.25-Parametern](page:ax25#page).

## Beenden bei offenen Verbindungen {#quit}

**Im Hintergrund weiterlaufen**
:   Das Fenster wird geschlossen, die Verbindungen bleiben bestehen. Beim nächsten Öffnen steht auch der inzwischen empfangene
    Text in den Konsolen.

**Beenden**
:   Das Programm endet und speichert den Zustand der Verbindungen. Beim nächsten Start setzt es sie fort, sofern die
    Gegenstation sie noch nicht aufgegeben hat.

## Befehlszeile {#keys}

`Esc` öffnet eine Befehlszeile: `c DB0XYZ` baut eine Verbindung auf, `d` trennt sie. Alle Tasten stehen unter
[Tasten, Dateien, Befehlszeile](page:reference).
