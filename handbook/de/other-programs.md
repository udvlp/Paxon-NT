Ein TNC oder eine Soundkarte gehört immer nur einem Programm. Möchtest du neben Paxon noch ein anderes benutzen, etwa eine
Karte für APRS, lässt du es über Paxon laufen: Paxon behält das Gerät, das andere Programm empfängt und sendet mit.

## Einschalten {#switch-on}

1. Klicke rechts in der Menüzeile auf den Namen des Rechners und wähle **Von anderen Rechnern erreichbar**.
2. Öffne die Seite **KISS-Server** und setz den Haken bei **KISS-Server einschalten**.
3. Klicke auf **Übernehmen**. Darunter steht nun, unter welcher Adresse der Server läuft.
4. Wähle im anderen Programm als Anschluss *KISS über TCP* (oft auch *TCPKISS* oder *Network KISS*) und trag als Adresse
   `127.0.0.1` und als Port `8001` ein.

![Die Seite „KISS-Server“ mit einem verbundenen Programm](scene:kiss-server)

Sobald sich das Programm verbindet, steht es auf der Seite. Was es sendet, siehst du im [Monitor](page:monitor) von Paxon.

## KISS oder AGWPE? {#which}

| Seite | Für Programme, die |
|---|---|
| **KISS-Server** | einen TNC im KISS-Modus über das Netz ansprechen; das können fast alle |
| **AGWPE-Server** | mit der AGW Packet Engine arbeiten; sie können auch den Monitor mitlesen |

Du kannst beide zugleich einschalten, jeder braucht seinen eigenen Port. Üblich sind 8001 für KISS und 8000 für AGWPE.

Über den AGWPE-Server empfangen und senden Programme einzelne Pakete, wie APRS sie braucht. Verbindungen zu einer Mailbox
oder einem Digipeater baut Paxon für sie nicht auf; das Programm bekommt sofort die Antwort, dass die Station sich nicht
meldet. Ein Programm, das Verbindungen selbst aufbauen kann, tut das über KISS.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Nur Programme auf diesem Rechner** | Kein anderer Rechner kommt heran. |
| **Auch Programme im lokalen Netz** | Auch Programme auf anderen Rechnern; sie brauchen die Adresse dieses Rechners statt `127.0.0.1`. |
| **Kanal** | Ein Funkkanal, oder **Alle Kanäle**: Dann wählt das Programm den Kanal über seine Nummer. Die Liste unten nennt sie. |
| **Programme bekommen auch, was Paxon und andere Programme senden** | Ohne Haken bekommen sie nur, was über Funk hereinkommt. |

::: warning
Weder KISS noch AGWPE kennt ein Passwort. Wer den Port erreicht, kann über deine Funkgeräte senden. Öffne ihn nur in einem
Netz, dem du traust, und gib ihn nie im Router für das Internet frei.
:::

## Es klappt nicht? {#trouble}

„Läuft noch nicht“
:   Ein anderes Programm benutzt den Port schon, oft Dire Wolf mit 8001. Gib einen anderen an, hier und im Programm.

„Mit Port 8001 dieses Rechners verbindet sich schon ein Gerät von Paxon“
:   Du benutzt Dire Wolf als [Gerät](page:devices), und dort lauscht Dire Wolf selbst. Nimm für den Server einen anderen
    Port, zum Beispiel 8002.

Das Programm empfängt nichts
:   Steht es auf der Seite als verbunden? Dann vergleich die Nummer des Kanals. Manche Programme zählen ab 0, andere ab 1.

Das Programm sendet nicht
:   Der Kanal muss in Paxon bereit sein. Sieh in den Monitor: Steht das Paket dort, hat Paxon es gesendet.

Ein Kanal fehlt in der Liste
:   TNCs im Hostmode und FlexNet geben keine rohen Pakete heraus. Mit ihnen geht es nicht.
