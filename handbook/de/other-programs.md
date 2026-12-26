Ein TNC oder eine Soundkarte gehört immer nur einem Programm. Möchtest du neben Paxon noch ein anderes benutzen, etwa eine
Karte für APRS, lässt du es über Paxon laufen: Paxon behält das Gerät, das andere Programm empfängt und sendet mit.

## Einschalten {#switch-on}

1. Klicke rechts in der Menüzeile auf den Namen des Rechners und wähle **Von anderen Rechnern erreichbar**.
2. Öffne die Seite **KISS-Server** und setz den Haken bei **KISS-Server einschalten**.
3. Klicke auf **Übernehmen**. Darunter steht nun, unter welcher Adresse der Server läuft.
4. Wähle im anderen Programm als Anschluss *KISS über TCP* (oft auch *TCPKISS* oder *Network KISS*) und trag als Adresse
   `127.0.0.1` und als Port `8001` ein.

![Die Seite »KISS-Server« mit einem verbundenen Programm](scene:kiss-server)

Sobald sich das Programm verbindet, steht es auf der Seite. Was es sendet, siehst du im [Monitor](page:monitor) von Paxon.

## KISS oder AGWPE? {#which}

| Seite | Für Programme, die |
|---|---|
| **KISS-Server** | einen TNC im KISS-Modus über das Netz ansprechen; das können fast alle |
| **AGWPE-Server** | mit der AGW Packet Engine arbeiten; sie können auch Verbindungen aufbauen und den Monitor mitlesen |

Du kannst beide zugleich einschalten, jeder braucht seinen eigenen Port. Üblich sind 8001 für KISS und 8000 für AGWPE.

Für APRS eignen sich beide: Die Programme empfangen und senden einzelne Pakete.

## Verbindungen {#connections}

Über den AGWPE-Server verbindet sich ein Programm auch mit einer Mailbox oder einem Digipeater, und andere Stationen können
es rufen. Es benutzt das Rufzeichen, das du im Programm einträgst. Gib ihm ein eigenes, mit einer anderen SSID als Paxon:
Rufe an ein Rufzeichen von Paxon gehen immer an Paxon. Wollen zwei Programme dasselbe Rufzeichen, bekommt es das erste.

Diese Verbindungen belegen keinen Kanal in Paxon. Die Seite **AGWPE-Server** zeigt sie hinter dem Programm, und im
[Monitor](page:monitor) liest du sie mit. Endet das Programm, beendet Paxon seine Verbindungen.

Ein Programm, das Verbindungen selbst aufbaut, kann das auch über KISS, aber nicht über einen TNC im Hostmode oder FlexNet.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Nur Programme auf diesem Rechner** | Kein anderer Rechner kommt heran. |
| **Auch Programme im lokalen Netz** | Auch Programme auf anderen Rechnern; sie brauchen die Adresse dieses Rechners statt `127.0.0.1`. |
| **Nur diese Adressen** | Von den Programmen im Netz nur die unter diesen Adressen, durch Kommas getrennt. `192.168.1.0/24` ist ein ganzes Netz. Leer: alle. |
| **Kanal** | Ein Funkkanal, oder **Alle Kanäle**: Dann wählt das Programm den Kanal über seine Nummer. Die Liste unten nennt sie. |
| **Programme bekommen auch, was Paxon und andere Programme senden** | Ohne Haken bekommen sie nur, was über Funk hereinkommt. |

::: warning
Weder KISS noch AGWPE kennt ein Passwort. Wer den Port erreicht, kann über deine Funkgeräte senden. Öffne ihn nur in einem
Netz, dem du traust, am besten nur für die Adressen, die du brauchst, und gib ihn nie im Router für das Internet frei.
:::

## Es klappt nicht? {#trouble}

»Läuft noch nicht«
:   Ein anderes Programm benutzt den Port schon, oft Dire Wolf mit 8001. Gib einen anderen an, hier und im Programm.

»Mit Port 8001 dieses Rechners verbindet sich schon ein Gerät von Paxon«
:   Du benutzt Dire Wolf als [Gerät](page:devices), und dort lauscht Dire Wolf selbst. Nimm für den Server einen anderen
    Port, zum Beispiel 8002.

Das Programm empfängt nichts
:   Steht es auf der Seite als verbunden? Dann vergleich die Nummer des Kanals. Manche Programme zählen ab 0, andere ab 1.

Das Programm sendet nicht
:   Der Kanal muss in Paxon bereit sein. Sieh in den Monitor: Steht das Paket dort, hat Paxon es gesendet.

Das Programm bekommt keine Verbindung zu einer Station
:   Benutzt es den **AGWPE-Server**, und stimmt die Nummer des Kanals? Im Monitor siehst du, ob Paxon die Station ruft und
    ob sie antwortet.

Niemand erreicht das Programm
:   Es muss sein Rufzeichen beim Start anmelden, und Paxon darf nicht dasselbe haben.

Das Programm empfängt über einen TNC im Hostmode oder FlexNet, sendet aber nicht
:   Diese Geräte nehmen von ihm nur UI-Pakete mit Text an, wie APRS sie sendet, und Verbindungen über den
    **AGWPE-Server**.

Ein Kanal fehlt in der Liste
:   Die Kanäle eines TNCs im Hostmode und von FlexNet gibt es nur, solange das Gerät läuft.
