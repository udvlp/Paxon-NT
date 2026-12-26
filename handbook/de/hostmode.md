Im Hostmode macht der TNC die Verbindungen selbst: Er ruft, bestätigt und wiederholt. Paxon gibt ihm nur Befehle und Text.
Nimm dieses Gerät für einen TNC2, TNC3 oder PTC-II mit »The Firmware« oder der Software von WA8DED, wenn du ihn so weiter
betreiben willst wie bisher.

## Hostmode oder KISS? {#or-kiss}

| | Hostmode | [KISS](page:kiss) |
|---|---|---|
| wer die Verbindung führt | der TNC | Paxon |
| Verbindungen zugleich | so viele, wie der TNC Kanäle hat | so viele, wie Paxon Kanäle hat |
| AX.25 2.2, Zeiten einstellen | was der TNC kann, mit seinen Befehlen | in Paxon auf der Seite [**AX.25**](page:ax25) |
| [Link-Inspektor](page:ax25#inspector) | nur ein Teil der Werte | alle Werte |

Hast du die Wahl, nimm KISS. »The Firmware« kann beides.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit »The Firmware« oder WA8DED im EPROM |
| TNC3, zum Beispiel TNC3S | kann Hostmode ab Werk |
| SCS PTC-II, PTC-IIpro, PTC-IIe, PTC-IIusb | Beim PTC-II ist auch Pactor ein Funkkanal in Paxon. |
| SCS Tracker und DSP TNC | am USB-Kabel eine serielle Schnittstelle |

Das sind Beispiele nach den Angaben der Hersteller; nicht jedes davon ist mit Paxon NT erprobt.

Nicht geeignet sind TNCs, deren Host-Mode ein eigener des Herstellers ist: die von Kantronics (KPC-3, KAM) und der PK-232 von
AEA. Nimm für sie [KISS](page:kiss).

## Was du brauchst {#needs}

- einen TNC mit Hostmode. Ein TNC2 mit der Software von TAPR hat keinen; nimm für ihn KISS.
- eine serielle Schnittstelle oder einen USB-Adapter,
- die Baudrate, auf die der TNC eingestellt ist, oft 9600 oder 38400.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `Hostmode`.
2. Wähle den **Anschluss**. Wie er heißt, steht unter [Geräte verwalten](page:devices#serial-ports).
3. Wähle die **Baudrate** des TNCs. Voreingestellt ist 38400.
4. Klicke auf **OK** und dann auf **Übernehmen**.

Paxon schaltet den TNC selbst in den Hostmode und gibt seinen Kanälen deine Rufzeichen. Der Status zeigt dabei »Schalte in
Hostmode« und am Ende **Bereit**.

## Befehle an den TNC {#init}

Unter **Initialisierung** stehen Befehle, die der TNC bei jedem Start bekommt, unter **Deinitialisierung** die für das Ende.
Schreib in jede Zeile einen, ohne `Esc` davor. Bei »The Firmware« sind das zum Beispiel:

| Zeile | Bedeutung |
|---|---|
| `T 25` | TXDELAY 250 Millisekunden |
| `P 63` | Persistenz |
| `W 10` | Slottime 100 Millisekunden |
| `O 4` | höchstens 4 Pakete auf einmal |

Befehle, die mit `C`, `D`, `I`, `M`, `Q` oder `Y` beginnen, lässt Paxon aus, denn Verbindungen, Rufzeichen, Monitor und die
Zahl der Kanäle regelt es selbst. Was der TNC zu den anderen sagt, steht im Monitor.

## Prüfen {#check}

Der Status ist **Bereit**, und mit `F12` siehst du im [Monitor](page:monitor), was der TNC hört. Er zeigt nur, was der TNC
ihm meldet; Pakete fremder Protokolle fehlen oft.

## Es klappt nicht? {#trouble}

»TNC antwortet nicht«
:   Prüf Strom und Kabel. Meist stimmt die Baudrate nicht: Am TNC2 stellst du sie mit Schaltern ein.

Es bleibt bei »Schalte in Hostmode«
:   Der TNC versteht den Befehl dazu nicht. Er hat eine Software ohne Hostmode, oder er steht noch im KISS-Modus. Schalt ihn
    aus und wieder ein; hilft das nicht, nimm ein [KISS](page:kiss)-Gerät.

Ein Anruf wird abgewiesen, obwohl in Paxon Kanäle frei sind
:   Der TNC hat weniger Kanäle als Paxon, bei älterer Software oft nur vier.
