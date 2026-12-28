Beim ersten Start sind Sprache und Updatesuche festzulegen, danach das Rufzeichen und mindestens ein
[Gerät](page:choose-device).

## Sprache {#language}

Paxon übernimmt die Sprache des Systems, wenn sie Deutsch oder Englisch ist, und fragt sonst nach einer von sieben: Deutsch, Englisch,
Französisch, Italienisch, Niederländisch, Portugiesisch und Spanisch. Ändern lässt sie sich unter **Extras › Sprache**, ohne Neustart.
In ihr sendet Paxon auch seine Texte an Stationen, etwa Antworten auf [Fernsteuerbefehle](page:remote-commands); für einzelne Stationen
legt die [Stationsdatenbank](page:stations#general) eine andere fest.
Unter Linux zählt die Locale `C` als Englisch, auch wenn gar keine gesetzt ist.

## Suche nach neuen Versionen {#consent}

Nach deiner Zustimmung fragt Paxon bei jedem Start und danach stündlich bei GitHub nach der neuesten Version. Übertragen werden dabei nur
IP-Adresse und Programmversion. Ohne Zustimmung fragt Paxon nur, wenn du **Info › Nach Updates suchen** wählst; ändern lässt sich das unter
**Extras › Einstellungen › Erweitert**.

::: since 4.0.4066
Die Frage danach steht beim ersten Start in einem Streifen über der Konsole, bis sie mit **Ja** oder **Nein** beantwortet ist.

![Die Frage nach der Zustimmung](scene:update-question)
:::

## Eigene Rufzeichen {#callsign}

1. Wähle **Extras › Einstellungen**, Seite **Allgemein**.
2. Klicke unter **Eigene Rufzeichen** auf **Hinzufügen**.
3. Trag unter **Rufzeichen** das Rufzeichen ohne SSID ein, zum Beispiel `DL1ABC`.
4. Markiere unter **SSIDs** die SSIDs, die Paxon benutzen darf.
5. Bestätige mit **OK**, danach auch die Einstellungen.

![Das eigene Rufzeichen mit drei SSIDs](scene:own-callsign)

Paxon ruft unter diesen Rufzeichen und nimmt Verbindungen an sie an.

## SSIDs {#ssid}

Die SSID (0 bis 15) ist Teil der AX.25-Adresse und unterscheidet mehrere Stationen unter einem Rufzeichen. `DL1ABC` und
`DL1ABC-0` sind dieselbe Adresse.

Eine Verbindung ist durch Funkkanal, Quell- und Zielrufzeichen bestimmt. Für mehrere gleichzeitige Verbindungen zur selben
Gegenstation sind deshalb verschiedene eigene SSIDs nötig. Laufen auf demselben Kanal weitere Programme unter deinem Rufzeichen,
etwa für APRS, brauchen auch sie eine eigene SSID.
