Ein *Relay* vermittelt zwischen Rechnern, die einander nicht direkt erreichen, etwa hinter NAT, CGNAT oder im Mobilfunknetz.
Funkrechner und Laptop bauen beide eine ausgehende Verbindung zum Relay auf; Portfreigabe, DynDNS und VPN entfallen. Im selben Netz genügt
der [direkte Weg](page:lan).

![Funkrechner und Laptop verbinden sich ausgehend mit dem Relay](drawing:relay)

## Voraussetzungen {#needs}

- Paxon läuft auf dem Funkrechner; siehe [Betrieb ohne Fenster](page:without-window).
- Beide Netze lassen ausgehendes HTTPS (TCP-Port 443) zu.
- Der Core meldet sich am Relay nur nach ausdrücklichem Einschalten an.

## Funkrechner einrichten {#radio-computer}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Für andere Rechner freigeben**.
2. Schalte auf der Seite **Zugang** die Option **Auch über das Internet (Relay)** ein und klicke auf **Übernehmen**.
3. Warte, bis »Beim Relay angemeldet« mit der *Relay-Kennung* erscheint.
4. Klicke auf **Rechner zulassen**, vergib einen Namen und klicke auf **Zulassen**.
5. Übertrag die Zugangszeile auf den Laptop.

![Die Seite »Zugang« mit eingeschaltetem Relay](scene:relay)

Voreingestellt ist das öffentliche Relay `wss://relay.paxon.app`. Eine andere Adresse, etwa die eines [eigenen Relays](page:own-relay),
trägst du nach einem Klick auf **Mehr** ein.

::: tip
Schalte das Relay vor dem Zulassen ein. Die Zugangszeile enthält dann Relay und Kennung; bei einem früher erteilten Zugang fehlen sie.
:::

## Laptop einrichten {#laptop}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Anderen Rechner hinzufügen**.
2. Füg die Zugangszeile ein oder wähle mit **QR-Bild** eine Grafik des Codes.
3. Vergib einen Kurznamen und klicke auf **OK**.

Steht der Laptop zeitweise im selben Netz, trag unter **Von Hand** zusätzlich die lokale Adresse ein. Paxon versucht zuerst die Adresse,
dann das Relay.

Bei einem Zugang aus der Zeit vor dem Einschalten lassen sich **Relay** und **Relay-Kennung** ebenfalls unter **Von Hand** nachtragen; siehe
[Zugang ändern](page:manage-access#change).

Ohne Installation auf dem Laptop genügt ein Browser; siehe [Das Fenster im Browser](page:browser).

## Datenschutz {#privacy}

Die Verbindung ist zwischen Fenster und Core verschlüsselt. Das Relay kennt keine Schlüssel und kann weder Rufzeichen noch Texte oder
Dateien lesen. Es verarbeitet:

- die IP-Adressen beider Rechner,
- die Relay-Kennung,
- An- und Abmeldung, Beginn und Dauer der Sitzungen sowie die Datenmenge,
- Name und Version der Programme auf beiden Seiten und ob sie aus einer Veröffentlichung von Paxon stammen.

Wer die Relay-Kennung kennt, kann feststellen, ob der Core angemeldet ist, ihn ohne Schlüssel aber nicht erreichen. Einzelheiten zum
öffentlichen Relay enthält dessen [Datenschutzerklärung](https://paxon.app/datenschutz.html#relay).

## Grenzen des öffentlichen Relays {#limits}

| Größe | Grenze |
|---|---|
| Gleichzeitige Sitzungen je Core | 8 |
| Datenrate je Sitzung und Richtung | 256 kbit/s |
| Datenmenge je Core und Tag (UTC) | 200 MB |

Für den Packet-Betrieb genügt das; für große Dateiübertragungen zwischen den Rechnern ist der direkte Weg vorzuziehen.

## Fehlersuche {#trouble}

»Nicht beim Relay angemeldet«
:   Die Meldung nennt den Grund. Prüfe Internetzugang, DNS und die Adresse des Relays; sie beginnt mit `wss://`. Der Core wiederholt die
    Anmeldung selbst.

»Der andere Rechner ist nicht zu erreichen«
:   Der Funkrechner ist nicht am Relay angemeldet oder ausgeschaltet. Ohne Betriebsart für den Hintergrund endet Paxon dort mit dem
    letzten Fenster.

»Die Relay-Kennung ist ungültig«
:   Die Kennung umfasst 26 Zeichen. Übernimm sie aus dem Dialog **Für andere Rechner freigeben** des Funkrechners.
