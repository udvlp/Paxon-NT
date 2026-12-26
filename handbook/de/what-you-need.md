Packet Radio überträgt Daten nach dem Protokoll AX.25. Bei einer Verbindung sichert Layer 2 die Strecke: Die Gegenstation
quittiert jeden I-Frame, fehlende Frames werden wiederholt. Ohne Verbindung werden UI-Frames gesendet, etwa bei Baken und APRS;
sie werden nicht quittiert.

![Vom Rechner über das Funkgerät zum Digipeater und zur Mailbox](drawing:station)

## Rufzeichen {#licence}

Jeder Frame trägt das Rufzeichen des Absenders. Auch über [AXUDP](page:axudp) ist ein gültiges Rufzeichen nötig, denn die
Gegenstation kann die Verbindung auf einen Funkkanal weiterleiten.

Reiner Empfang ist ohne eingetragenes Rufzeichen möglich; der [Monitor](page:monitor) zeigt alle Frames auf dem Kanal.

## Rechner {#computer}

Paxon läuft unter Linux, unter macOS ab Version 11 und unter Windows ab Windows 7 SP1, auch auf einem Raspberry Pi. Besondere
Rechenleistung ist nicht erforderlich, auch nicht für das Soundmodem. Unter Linux benötigt das Fenster X11 oder Wayland.

## Anbindung an den Funkkanal {#device}

*Soundkarte*
:   Paxon moduliert und demoduliert selbst: AFSK mit 300 und 1200 Bit/s, FSK nach G3RUH mit 9600 Bit/s. Nötig ist eine
    NF-Verbindung mit PTT, über ein Interface oder die USB-Soundkarte im Transceiver.

*TNC*
:   Modem und HDLC liegen im TNC. Unterstützt werden unter anderem KISS, 6PACK und Hostmode.

*IP*
:   AXUDP transportiert AX.25-Frames über Internet oder HAMNET zu einem Digipeater, ohne eigenes Funkgerät.

Welche Geräteart zu welcher Hardware gehört, steht unter [Geräteauswahl](page:choose-device).

## Gegenstation {#other-station}

Für die erste Verbindung brauchst du einen Digipeater oder eine Mailbox in Reichweite, mit Frequenz, Ablage und Datenrate. Auf
2 m sind 1200 Bit/s AFSK üblich, auf 70 cm auch 9600 Bit/s FSK.
