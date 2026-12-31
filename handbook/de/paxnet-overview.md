PaxNet ist der Knoten in Paxon. Er verbindet mehrere Funkkanäle und IP-Strecken: Stationen connecten ihn, nennen am Prompt ihr Ziel und
werden dorthin durchgereicht. Mit Nachbarknoten tauscht er Ziele über FlexNet und NET/ROM aus.

Für den Betrieb als Terminal ist PaxNet nicht erforderlich. Es ist ausgeschaltet, bis du es einrichtest.

![Benutzer, Nachbarn und das eigene Terminal an PaxNet](drawing:paxnet)

## Funktionsumfang {#functions}

| Bereich | Funktionen |
|---|---|
| Benutzer | Prompt mit den Befehlen von FlexNet, Connects über alle Kanäle, Suche nach Stationen, Convers |
| Transit | Connects durch den Knoten, je Teilstrecke eine eigene Verbindung; UI-Frames werden wiederholt |
| FlexNet | Laufzeitmessung, Ziele, Wegsuche, Kopfkompression, Nachbarn finden sich selbst |
| NET/ROM | `NODES`, Circuits, INP3 |
| Funkkanal | DAMA-Master, mehrere Kanäle an einem Sender |
| Betrieb | Baken, Sperrliste, Wartung durch den Sysop über Funk, kurzer Neustart ohne Verlust der Verbindungen |

Nicht enthalten ist ein IP-Router. Eine vorhandene Mailbox lässt sich [anschließen](page:paxnet-local).

::: since 4.0.4069
PaxNet hat auch eine [eigene Mailbox](page:paxnet-mailbox) für Nachrichten am Knoten, ohne Store and Forward.
:::

## Kanäle {#channels}

PaxNet arbeitet auf allen Geräten, bei denen Paxon Layer 2 selbst führt: AXUDP, AXIP, IPKISS, 6PACK, KISS seriell und über TCP, SRP,
AATiS-Modems, TNC7multi, PR430, AGWPE und Soundmodem. Hostmode-TNCs und `PC/FlexNet` führen Layer 2 im Gerät und eignen sich nicht für Links
zu Nachbarn.

::: since 4.0.4066
Als [Zugang](page:paxnet-ports#access) für Benutzer nutzt PaxNet auch Hostmode-TNCs und `PC/FlexNet`.
:::

## Erprobte Gegenstellen {#tested}

| Software | Erprobt |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, Convers, als Slave am DAMA-Master |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet mit der FlexNet-Erweiterung |
| FlexNet32 3.3g | FlexNet über AXUDP |
| conversd-saupp 1.70a | Convers über TCP |

## Betriebsart {#mode}

Der Knoten läuft im Core, einer je Core. Mit eingeschaltetem PaxNet läuft dieser nach dem letzten Fenster weiter, bis zur Abmeldung am
Rechner. Für den Dauerbetrieb eignet sich der [Dienst](page:without-window#system-service), auch auf einem
[Rechner ohne Desktop](page:paxnet-headless).

## Genehmigung {#licence}

Ein Knoten auf Funk ist eine automatisch arbeitende Station. Je nach Land sind dafür ein eigenes Rufzeichen oder eine besondere Zuteilung
erforderlich, in Deutschland durch die Bundesnetzagentur. Kläre das, bevor PaxNet auf einem Funkkanal sendet. Zum Kennenlernen genügt
eine AXUDP-Strecke.

## Seiten dieses Teils {#pages}

| Aufgabe | Seite |
|---|---|
| Knoten in Betrieb nehmen | [PaxNet einrichten](page:paxnet-setup) |
| Knoten benutzen | [Befehle am Prompt](page:paxnet-visitor), [Convers](page:convers) |
| Mit anderen Knoten verbinden | [Nachbarn](page:paxnet-neighbours), [Convers-Partner](page:convers-partners) |
| Funkkanäle anpassen | [Kanäle und Portnummern](page:paxnet-ports) |
| Mailbox betreiben | [Eingebaute Mailbox](page:paxnet-mailbox) |
| Mailbox anschließen | [Mailbox am Knoten](page:paxnet-local) |
| Über Funk warten | [Sysop](page:paxnet-sysop) |
| Überwachen, sperren, Baken senden | [Betrieb](page:paxnet-operation) |
