Auf dieser Seite rufst du einen Digipeater, liest seine Begrüßung, gibst ihm einen Befehl und trennst die Verbindung
wieder. Das dauert fünf Minuten. Im Beispiel heißt du `DL1ABC` und der Digipeater `DB0XYZ`; setz dein Rufzeichen und
einen Digipeater ein, den du hören kannst.

## Vorher {#before}

Zwei Dinge müssen eingerichtet sein:

- dein Rufzeichen unter **Extras › Einstellungen › Allgemein**,
- ein Anschluss ans Funkgerät oder ins Netz unter **Extras › Einstellungen › Geräte**.

Ob der Anschluss bereit ist, zeigt das Antennensymbol ganz rechts in der Menüzeile. Mit grünem Punkt kann es losgehen.
Ist der Punkt rot, halte die Maus darüber: Der Hinweis nennt das Gerät und den Grund.

## Verbinden {#connect}

1. Klicke in der Leiste unter dem Eingabebereich auf einen freien Kanal, am besten den ersten.
2. Wähle **Verbindung › Verbinden** oder den Knopf **Verbinden** in der Befehlsleiste.
3. Trag bei **Station** das Rufzeichen ein: `DB0XYZ`. Groß- und Kleinschreibung sind egal.
4. Prüfe bei **Eigenes Rufzeichen**, ob deins dasteht.
5. Wähle unter **Kanäle**, worüber du rufst. Mit nur einem Anschluss ist er schon gewählt.
6. Klicke auf **OK**.

![Der Dialog „Verbinden“ mit der Station DB0XYZ](scene:connect)

Unten links in der Statuszeile steht jetzt **Verbinde...**. Dein Rechner sendet, der Digipeater antwortet, und in der
Konsole erscheint:

```
DL1ABC: Verbunden mit DB0XYZ
```

Gleich danach kommt meist die Begrüßung des Digipeaters. Damit steht deine erste Verbindung.

::: tip
Hörst du den Digipeater nur über einen anderen, schreib den anderen dahinter: `DB0XYZ DB0ABC` ruft `DB0XYZ` über
`DB0ABC`.
:::

## Einen Befehl geben {#command}

Am Ende seiner Begrüßung wartet der Digipeater auf dich, oft mit einem Zeichen wie `=>`.

1. Klicke in den Eingabebereich, das schmale Feld unter der Konsole.
2. Tippe `h` und drücke `Enter`. Viele Digipeater zeigen darauf ihre Befehle.
3. Lies die Antwort, dann probier `mh`: Das ist bei vielen die Liste der zuletzt gehörten Stationen.

![Verbunden mit DB0XYZ, der Befehl mh und seine Antwort](scene:main-connected)

Was du sendest, steht rot in der Konsole, was von der Gegenstation kommt, blau. Welche Befehle es gibt, bestimmt der
Digipeater, nicht Paxon.

Über Funk darf eine Antwort dauern: Alle auf der Frequenz teilen sich denselben Kanal. Im Monitor ganz unten siehst du
dabei zu, was gesendet und gehört wird.

## Trennen {#disconnect}

Wähle **Verbindung › Trennen** oder den Knopf **Trennen**. In der Konsole steht dann:

```
DL1ABC: Getrennt von DB0XYZ
```

Viele Digipeater kennen auch einen Befehl dafür, meistens `q`. Der gelesene Text bleibt in der Konsole stehen.

## Es passiert nichts? {#trouble}

**Verbinde...** steht lange da, dann meldet die Konsole „Verbindungsfehler“
:   Niemand hat geantwortet. Paxon hat es zehnmal versucht. Prüfe Frequenz, Rufzeichen und ob dein Funkgerät beim
    Verbinden überhaupt auf Senden geht.

Der Sender geht an, aber keiner antwortet
:   Meist ist der Ton zu laut oder zu leise, oder der Sender braucht länger, bis er steht. Sieh im Monitor nach, ob du den
    Digipeater hörst: Kommt dort nie eine blaue Zeile, liegt es am Empfang.

Die Konsole meldet „Besetzt“
:   Der Digipeater hat dich gehört und abgelehnt. Er nimmt gerade keine Verbindung an; versuch es später.

Unter **Kanäle** ist nichts zu wählen
:   Kein Anschluss ist bereit. Klicke auf das Antennensymbol rechts in der Menüzeile, es öffnet die Seite **Geräte**.

Statt **Verbinden** öffnet sich **UI-Ziel einstellen**
:   Der Monitor ist gewählt. Klicke zuerst auf einen freien Kanal.
