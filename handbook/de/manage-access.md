Der Laptop führt eine Liste der Rechner, mit denen er arbeitet; der Funkrechner eine Liste der Rechner, die er zulässt.

## Liste der Rechner {#list}

**Verwalten** am Ende der Liste in der Menüzeile öffnet den Dialog **Rechner verwalten**.

![Der Dialog »Rechner verwalten«](scene:manage-computers)

- **Kurzname** ändert die Bezeichnung in der Menüzeile.
- **Nach oben** und **Nach unten** legen die Reihenfolge fest.
- **Entfernen** löscht den Eintrag samt Schlüssel vom Laptop. Auf dem Funkrechner bleibt der Zugang bestehen, bis er dort gesperrt wird.
- **Zugang ändern** ersetzt Adresse, Schlüssel und Relay.

## Zugang ändern {#change}

Erforderlich nach einem neuen Schlüssel, einer neuen Adresse oder dem nachträglichen Einschalten des Relays:

1. Wähle den Rechner und klicke auf **Zugang ändern**.
2. Füg die neue Zugangszeile ein oder ändere die Angaben unter **Von Hand**.
3. Klicke auf **OK**. Paxon prüft die Verbindung; bei nicht erreichbarem Funkrechner speichert **Trotzdem übernehmen** den Zugang
   ungeprüft.
4. Schließe **Rechner verwalten** mit **OK**.

Betrifft die Änderung den gerade benutzten Rechner, wirkt sie ab dem nächsten Start von Paxon.

## Zugelassene Rechner {#allowed}

Auf dem Funkrechner zeigt **Für andere Rechner freigeben** unter **Zugelassene Rechner** jeden erteilten Zugang mit dem Datum der
letzten Verbindung.

- **Sperren** trennt den Rechner sofort und macht seinen Schlüssel ungültig, auch am Relay.
- **Rechner zulassen** mit einem vorhandenen Namen erzeugt einen neuen Schlüssel; der alte verliert seine Gültigkeit.

Verwende für jeden Rechner einen eigenen Namen; Groß- und Kleinschreibung werden nicht unterschieden. So lässt sich ein verlorenes Gerät
sperren, ohne die übrigen Zugänge zu erneuern.

::: since 4.0.4061
**Für andere Rechner freigeben** öffnet sich auch vom Laptop aus, während er mit dem Funkrechner arbeitet; der Titel nennt dessen
Namen. Netzwerkadresse, Relay, KISS- und AGWPE-Server und die zugelassenen Rechner sind dann die des Funkrechners. Jeder zugelassene
Rechner kann weitere zulassen und andere sperren. Prüf daher nach dem Verlust eines Geräts, ob die Liste unbekannte Einträge enthält.

Paxon fragt nach, bevor sich der Laptop selbst aussperrt:

- Die Netzwerkadresse oder das Relay, über das er verbunden ist, wird geändert oder abgeschaltet.
- Paxon auf dem Funkrechner soll mit dem letzten Fenster oder sofort enden.
- Sein eigener Zugang wird gesperrt oder erhält einen neuen Schlüssel.

Der Core auf dem Funkrechner benötigt mindestens Version 4.0.4061, damit sich Rechner vom Laptop aus zulassen und sperren lassen. Dienste
richtest du am Funkrechner selbst ein.
:::

## Versionen {#versions}

Fenster und Core tauschen beim Verbinden ihre Versionen aus. Unterschiedliche Versionen arbeiten zusammen, solange das Protokoll
übereinstimmt. Andernfalls nennt Paxon beide Versionen und die zu aktualisierende Seite. Geräte einer neueren Art bietet das Fenster nur an,
wenn der Core sie kennt; ein älteres Fenster zeigt sie nicht an.

| Core auf dem Funkrechner | Vorgehen |
|---|---|
| älter als das Fenster | Paxon bietet die Aktualisierung der Gegenseite an |
| neuer als das Fenster | [Paxon auf dem Laptop aktualisieren](page:updates) |

## Gegenseite aktualisieren {#update}

Bei älterem Core erscheint in der Menüzeile links neben dem Rechner eine hervorgehobene Schaltfläche mit »Core« und der Version des Laptops.
Ein Klick darauf aktualisiert die Gegenseite. Dasselbe bewirkt »… aktualisieren« in der Liste der Rechner.

Der Funkrechner lädt dieselbe Version, die auf dem Laptop läuft, von GitHub, prüft die Prüfsumme, installiert sie und startet neu. Er ist
einige Minuten nicht erreichbar; Funkverbindungen nimmt er danach wieder auf.

::: since 4.0.4066
Während die Gegenseite installiert, ist die Schaltfläche grau.
:::

| Installation auf dem Funkrechner | Aktualisierung vom Laptop aus |
|---|---|
| Linux-Pakete, Core als Dienst des Rechners | ja |
| Linux-Pakete, übrige Betriebsarten | nein; Paketverwaltung des Funkrechners |
| AppImage, macOS | ja |
| Windows, Core als Dienst des Rechners | ja |
| Windows-Installationsprogramm, übrige Betriebsarten | nur bei geöffnetem Fenster auf dem Funkrechner |
| ZIP, `tar.gz` | nein |

## Fehlersuche {#trouble}

»Paxon auf … kann sich nicht selbst aktualisieren«
:   Die Meldung nennt den Grund, meist die Art der Installation nach der Tabelle oben. Aktualisiere den Funkrechner von Hand.

»… der Dienst PaxonCoreUpdate fehlt«
:   Der Windows-Dienst stammt aus einer älteren Version. Führe auf dem Funkrechner als Administrator
    `paxon-core --install-service --system` aus.

»… hat schon diese oder eine neuere Version«
:   Die Aktualisierung ist bereits erfolgt. Paxon verbindet sich nach dem Neustart des Core wieder.
