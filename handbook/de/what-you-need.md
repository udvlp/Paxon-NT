Packet Radio ist Text über Funk: Ein Rechner zerlegt, was du schreibst, in kleine Pakete, das Funkgerät sendet sie, und
die Gegenstation bestätigt jedes. Geht ein Paket verloren, schickt der Rechner es noch einmal. Darum kommt der Text am
Ende vollständig an. Digipeater auf Bergen und Türmen reichen Pakete weiter, wenn es direkt nicht reicht, und in
Mailboxen liegen Nachrichten zum Nachlesen. Einige Digipeater sind zusätzlich über das Internet erreichbar.

![Vom Rechner über das Funkgerät zum Digipeater und zur Mailbox](drawing:station)

## Lizenz und Rufzeichen {#licence}

Packet Radio läuft auf Amateurfunkfrequenzen. Zum Senden brauchst du ein Amateurfunkzeugnis und ein eigenes Rufzeichen;
es steht in jedem Paket, das du sendest. Das gilt auch für Verbindungen über das Internet, denn die Gegenstation kann
sie auf eine Funkfrequenz weitergeben.

Zuhören darfst du in Deutschland auch ohne: Der [Monitor](page:main-window#monitor) zeigt, was auf der Frequenz los ist,
selbst wenn du nie sendest.

## Der Rechner {#computer}

Ein gewöhnlicher PC oder Mac genügt, auch ein Raspberry Pi. Paxon läuft unter Windows ab Windows 7, unter macOS ab
Version 11 und unter Linux. Schnell sein muss der Rechner nicht.

## Der Anschluss {#device}

Zwischen Rechner und Funkgerät sitzt etwas, das aus Text Töne macht und umgekehrt. Dafür gibt es zwei Wege:

*Soundkarte*
:   Der Rechner erzeugt die Töne selbst. Du brauchst ein Kabel oder ein kleines Interface zwischen Soundkarte und
    Funkgerät. Viele neuere Funkgeräte haben die Soundkarte schon eingebaut und brauchen nur ein USB-Kabel.

*TNC*
:   Ein eigenes Gerät übernimmt das Umwandeln. Hast du noch eins aus früheren Zeiten, kannst du es fast immer
    weiterverwenden.

Ganz ohne Funkgerät geht es auch: mit einer Verbindung über das Internet zu einem Digipeater, dessen Betreiber
dich dort einträgt. Was für dich passt, klärt die Seite [Welcher Anschluss?](page:choose-device)

## Jemand am anderen Ende {#other-station}

Du brauchst einen Digipeater, eine Mailbox oder einen Freund in Reichweite. Frag im Ortsverband nach der Frequenz des
nächsten Digipeaters und seiner Geschwindigkeit: meist 1200 Bit/s, manchmal 9600.

Hast du ihn gefunden, stell die Frequenz am Funkgerät ein und hör hin. Kurze kratzende Töne sind Pakete.

## Weiter {#next}

Als Nächstes kommt Paxon auf den Rechner: [Installieren](page:install). Hast du bisher mit Paxon 3 gearbeitet, lies
danach den [Umstieg von Paxon 3](page:from-paxon3); vieles ist dann schon eingestellt.
