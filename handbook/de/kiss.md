Ein TNC ist ein Modem für Funk. Im KISS-Modus wandelt er nur Töne in Daten um, alles andere macht Paxon. Fast jeder TNC kann
KISS, auch die in manchen Funkgeräten eingebauten.

## Was du brauchst {#needs}

- den TNC mit Strom und Kabel zum Funkgerät,
- eine serielle Schnittstelle oder einen USB-Adapter dafür,
- die Baudrate, mit der er zum Rechner spricht. Sie steht in seinem Handbuch, oft ist es 9600.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `KISS`.
2. Wähle die **Schnittstelle**. Wie sie heißt, steht unter [Geräte verwalten](page:devices#serial-ports).
3. Wähle die **Baudrate**.
4. Ist dein TNC nicht schon im KISS-Modus, geh auf die Seite **KISS-Modus**, siehe unten.
5. Klicke auf **OK** und dann auf **Übernehmen**.

## In den KISS-Modus schalten {#kiss-mode}

Viele TNCs starten mit einer eigenen Bedienung und müssen erst umgeschaltet werden. Paxon macht das bei jedem Öffnen:

![Die Seite „KISS-Modus“ mit der Vorlage für einen TNC2](scene:kiss-mode)

1. Wähle eine **Vorlage**, zum Beispiel „TNC2 (TAPR)“ oder „TNC2 (TheFirmware)“.
2. Klicke auf **Eintragen**. Die Befehle stehen dann unter **Zeilen vor dem Betrieb**.
3. Mit **KISS beim Schließen verlassen** ist der TNC nach Paxon wieder wie vorher.

Passt keine Vorlage, trag die Befehle aus dem Handbuch deines TNCs ein, eine Zeile je Befehl.

## Kenwood-Funkgeräte {#kenwood}

TH-D72, TH-D74, TH-D75 und TM-D710 haben einen TNC eingebaut. Das Funkgerät erscheint am USB-Kabel als serielle Schnittstelle.

1. Leg ein `KISS`-Gerät mit dieser Schnittstelle an.
2. Wähle auf der Seite **KISS-Modus** die Vorlage mit dem Namen deines Funkgeräts.
3. Wähle das **Datenband**, also welche Seite des Funkgeräts Daten macht, und die **Funkrate (Bit/s)**.
4. Klicke auf **Eintragen**, auf **OK** und auf **Übernehmen**.
5. Stell am Funkgerät auf dem Datenband die Frequenz des Digipeaters ein.

Diese Vorlagen stammen aus den Handbüchern von Kenwood und sind noch nicht an den Funkgeräten erprobt. Schreib uns, ob es bei
dir geht.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **KISS-Port** | bei TNCs mit mehreren Funkanschlüssen der gewünschte, sonst 0. Leg je Anschluss ein eigenes Gerät an. |
| **KISS-Prüfsumme** | schützt die Leitung zum Rechner. Nur einschalten, wenn der TNC dieselbe kann: SMACK oder RMNC. |
| **TXDELAY** | Wartezeit nach dem Einschalten des Senders, 25 sind 250 Millisekunden |
| **Parameter an TNC senden** | Paxon gibt dem TNC diese Zeiten. Ohne Haken gelten seine eigenen. |
| **RTS/CTS-Handshake** | nur wenn das Handbuch des TNCs es verlangt |

## Es klappt nicht? {#trouble}

„Fehler“ mit dem Namen der Schnittstelle
:   Es gibt sie nicht, oder ein anderes Programm benutzt sie. Unter Linux fehlt vielleicht das
    [Recht dazu](page:devices#serial-ports).

„Bereit“, aber im Monitor kommt nichts an
:   Der TNC ist noch nicht im KISS-Modus, oder die Baudrate stimmt nicht. Einen Fehler kann Paxon dabei nicht erkennen, weil
    ein TNC im KISS-Modus nichts von sich sagt. Dreh auch die Rauschsperre auf: Leuchtet am TNC die Lampe für Empfang?

Ich empfange, aber mein Sender geht nicht an
:   Prüf das Kabel zwischen TNC und Funkgerät und den TXDELAY.
