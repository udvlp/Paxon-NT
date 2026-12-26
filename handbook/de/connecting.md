Hast du die [erste Verbindung](page:first-connection) hinter dir, geht es hier um den Rest: mehrere Verbindungen zugleich,
Wege über andere Digipeater und die Frage, wer dich unter welchem Rufzeichen sieht.

## Kanäle {#channels}

Jede Verbindung liegt auf einem eigenen *Kanal*. Die Leiste unter dem Eingabebereich zeigt sie alle; ein Klick wechselt
dorthin. Wer Tasten mag: `F1` bis `F10` sind die Kanäle 1 bis 10, mit `Umschalt` sind es 11 bis 20, mit `Strg` 21 bis 30.

Ein gelbes Blatt vor dem Rufzeichen heißt: Dort ist etwas angekommen, während du woanders warst. Sehen kannst du es
auch nach dem Trennen noch, denn jeder Kanal behält seinen Text.

Ab Werk gibt es acht Kanäle, bis zu 40 sind möglich: **Extras › Einstellungen › Allgemein**, Feld **Kanäle**. Daneben
steht unter **Zeilen**, wie viel Text jeder Kanal behält.

## Station und Weg {#path}

Im Dialog **Verbinden** trägst du bei **Station** ein, wen du rufst, und dahinter, über wen:

| Eingabe | Bedeutung |
|---|---|
| `DB0XYZ` | direkt |
| `DB0ABC DB0XYZ` | `DB0ABC` über den Digipeater `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | erst über `DB0XYZ`, dann über `DB0ABC` |

Die Reihenfolge ist die, in der dein Paket unterwegs ist. Das Wort `via` darfst du dazwischenschreiben, Paxon überliest
es. Bis zu acht Digipeater sind erlaubt; über Funk werden schon zwei langsam, weil jeder jedes Paket wiederholt.

![Ein Weg über einen Digipeater und einer durch das Netz der Digipeater](drawing:path)

Moderne Digipeater können mehr: Du verbindest dich mit deinem nächsten und bittest ihn dort um das Ziel, meistens mit
`c DB0ABC`. Dann sorgt jeder Abschnitt selbst für seine Wiederholungen, und es geht zuverlässiger.

Zuletzt gerufene Stationen stehen in der Liste des Feldes; Paxon wählt den Funkkanal vom letzten Mal gleich mit.

## Der Funkkanal {#ports}

Unter **Kanäle** steht im selben Dialog, worüber du rufst: jedes bereite [Gerät](page:devices) mit seinem Namen. Wir
nennen das hier *Funkkanal*, damit es nicht mit den Kanälen der Leiste durcheinandergerät. Mit der Tastatur wählen ihn im
Dialog `F1` bis `F12`.

![Der Dialog „Verbinden“](scene:connect)

## Unter welchem Rufzeichen? {#my-call}

**Eigenes Rufzeichen** bietet deine Rufzeichen mit allen SSIDs an, die du dafür angekreuzt hast. Zwei Verbindungen zur
selben Station auf demselben Funkkanal brauchen verschiedene SSIDs, sonst kann niemand sie auseinanderhalten. Paxon
schlägt deshalb von sich aus eine vor, die gerade frei ist.

## Trennen {#disconnect}

**Verbindung › Trennen** beendet die Verbindung des gewählten Kanals ordentlich: Paxon meldet sich ab und wartet auf die
Bestätigung, in der Statuszeile steht **Trenne...**. Ein zweites **Trennen** wartet nicht mehr.

Bricht die Funkverbindung ab, meldet Paxon nach zehn vergeblichen Versuchen „Verbindungsfehler“ und gibt den Kanal frei.

## Paxon beenden {#quit}

Sind beim Beenden noch Verbindungen offen, fragt Paxon nach:

**Im Hintergrund weiterlaufen**
:   Das Fenster schließt sich, die Verbindungen bleiben. Beim nächsten Öffnen ist alles da, auch was inzwischen kam.

**Beenden**
:   Paxon hört auf, merkt sich die Verbindungen aber. Startest du es bald wieder, nimmt es sie auf, wenn die
    Gegenstation so lange gewartet hat.

## Mit der Tastatur {#keys}

`Esc` öffnet eine Befehlszeile. `c DB0XYZ` darin verbindet, `d` trennt. Alle Tasten stehen auf der Seite
[Tasten](page:reference).
