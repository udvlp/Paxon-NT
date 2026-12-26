Mit **Datei › Senden** schickst du Dateien und längere Texte. Ein Dialog führt dich in höchstens vier Schritten hindurch,
und meistens genügt der zweite: Datei wählen, **Fertigstellen**.

## Schritt für Schritt {#steps}

1. Verbinde dich mit der Station und wähle ihren Kanal.
2. Wähle **Datei › Senden**. Sag der Gegenstation vorher Bescheid, wenn dort jemand sitzt.
3. Wähle links **Datei(en)** und rechts das Protokoll. Klicke auf **Weiter**.
4. Klicke auf **Hinzufügen** und such die Dateien aus. Darunter steht, wie groß sie sind und wie lange es etwa dauert.
5. Klicke auf **Fertigstellen**.

![Der Senden-Dialog mit der Wahl des Protokolls](scene:send)

Die Dateien gehen nacheinander hinaus. Wie weit Paxon ist, zeigt die [Statuszeile](page:receive-files#progress); du kannst
inzwischen auf anderen Kanälen arbeiten. Was noch wartet, steht im selben Dialog unter **Warteschlange**. **Abbrechen** in
der Befehlsleiste beendet die laufende Übertragung.

Schneller geht es mit der Maus: Zieh eine Datei aus dem Dateimanager auf die Konsole oder auf einen Kanal der Leiste. Der
Dialog öffnet sich, und die Datei steht schon darin.

## Welches Protokoll? {#protocol}

Beide Seiten müssen dasselbe beherrschen. Weißt du nichts über die andere, frag, oder probier es in dieser Reihenfolge:

| Protokoll | Wofür |
|---|---|
| **Didadit** | Paxon und andere neuere Programme. Prüft jeden Abschnitt und macht nach einem Abbruch dort weiter. |
| **YAPP** | Mailboxen wie BPQMail und viele Programme außerhalb von Deutschland. Setzt fort, wenn die Gegenseite es kann. |
| **AutoBin** | fast jedes deutsche Terminalprogramm, DieBox und OpenBCM. Prüft am Ende, setzt nicht fort. |
| **7Plus** | Dateien, die als Nachricht in einer Mailbox liegen sollen, siehe [7Plus](page:seven-plus). |
| **GoText** | Texte an andere Terminals, die dort gleich in einer Datei landen. |
| **Text** | reiner Text, wie von Hand getippt. Die Gegenseite muss nichts können. |

## Bilder verkleinern {#picture}

Ein Foto aus dem Telefon hat mehrere Megabyte. Bei 1200 Bit/s wäre es Stunden unterwegs. Darum:

1. Wähl das Bild in der Liste und klicke auf **Bild verkleinern**.
2. Stell bei **Längere Kante** und **Qualität** ein, was dir genügt. Das Bild und die Dauer darunter zeigen dir das
   Ergebnis.
3. Klicke auf **OK**.

![Ein Foto wird vor dem Senden verkleinert](scene:shrink-picture)

Dein Original bleibt, wie es ist. **Bild einfügen** nimmt ein Bild aus der Zwischenablage, etwa ein Bildschirmfoto.

## Als ZIP und in Teilen {#zip}

**Als ZIP senden, wenn es dadurch kleiner wird** packt jede Datei, bei der es sich lohnt. Die Gegenstation muss sie
auspacken.

Große Dateien kannst du im Schritt danach mit **Teilen** zerlegen, etwa in 10 kB je Teil. Reißt die Verbindung ab, fehlt
nur ein Teil. Eine Paxon-Station setzt die Teile von selbst zusammen.

## Einen Text schreiben {#text}

1. Wähle im ersten Schritt **Texteingabe** statt **Datei(en)**.
2. Schreib auf der nächsten Seite deinen Text oder füg ihn ein.
3. Für eine Nachricht in einer Mailbox gehst du noch einen Schritt **Weiter**: Kreuz dort **Text nachher** an und trag
   `^Z` ein, das Zeichen fürs Ende der Nachricht.
4. Klicke auf **Fertigstellen**.

Mit **Text vorher** schickst du zuerst eine Zeile wie `s dl2abc Hallo`, dann ist der Befehl gleich dabei. Beide Texte
merkst du dir mit **Vorlagen**. Darin wird `%n` zum Namen der Datei, `%p` zur Nummer des Teils und `%q` zur Zahl aller
Teile.

Mit PGP unterschreiben lässt sich ein Text im letzten Schritt, siehe [PGP](page:pgp).

## Es klappt nicht? {#trouble}

Es passiert lange nichts
:   Die Gegenseite kennt das Protokoll nicht. Brich ab und versuch ein anderes.

**Fertigstellen** ist grau
:   Der Kanal ist nicht verbunden, oder es ist noch keine Datei gewählt.
