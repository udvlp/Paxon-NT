Paxon kann mit der Soundkarte senden und empfangen, ohne TNC und ohne ein weiteres Programm. Es erzeugt die Töne selbst und
wertet aus, was das Funkgerät hört.

## Was du brauchst {#needs}

Ein Funkgerät und eine Verbindung zum Rechner, die Ton in beide Richtungen bringt und den Sender einschaltet:

- *Funkgerät mit eingebauter USB-Soundkarte*: ein USB-Kabel, sonst nichts.
- *Jedes andere*: ein Interface mit eigener USB-Soundkarte, zum Beispiel Digirig oder SignaLink USB, und das Kabel für dein
  Funkgerät.

Für 1200 Bit/s genügen die Buchsen für Lautsprecher und Mikrofon. Für 9600 Bit/s braucht das Funkgerät eine Datenbuchse, die
dafür gebaut ist.

![Ton in beide Richtungen, dazu die Leitung, die den Sender einschaltet](drawing:sound-card)

## Geeignete Geräte {#hardware}

| Gerät | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` am USB-Kabel, sonst nichts |
| Yaesu FT-991A, Kenwood TS-590SG und andere mit USB-Soundkarte | `RTS` oder `DTR`, wie im Menü des Funkgeräts eingestellt |
| SignaLink USB | **keine**, es schaltet selbst |
| Digirig Mobile | `RTS` |
| AIOC, das Kabel für Handfunkgeräte von Baofeng, Quansheng und ähnliche | `CM108` |
| DRA-Serie und RA-35 von Masters Communications | `CM108` |

Digirig, SignaLink und DRA gibt es mit Kabeln für fast jedes Funkgerät mit Datenbuchse. Das sind Beispiele nach den Angaben der
Hersteller; nicht jedes davon ist mit Paxon NT erprobt.

## Anlegen in Paxon {#setup}

1. Schließ das Interface an und schalte das Funkgerät ein.
2. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `Soundmodem`.
3. Wähle bei **Eingang (Aufnahme)** und **Ausgang (Wiedergabe)** die Soundkarte des Interfaces. Lass dort nicht die normale
   Soundkarte stehen, sonst sendest du die Klänge deines Systems.
4. Wähle die **Betriebsart** deines Digipeaters, fast immer 1200 Bd AFSK.
5. Wähle unter **PTT**, wie der Sender eingeschaltet wird, siehe die nächste Tabelle.
6. Klicke auf **OK** und dann auf **Übernehmen**.

![Die Eigenschaften des Soundmodems](scene:soundmodem)

## Den Sender einschalten {#ptt}

| **PTT** | Für |
|---|---|
| **keine** | Interfaces, die am Ton selbst merken, dass gesendet wird (VOX), zum Beispiel SignaLink USB |
| `RTS`, `DTR` | Interfaces mit serieller Schnittstelle, zum Beispiel Digirig; wähl sie bei **PTT-Schnittstelle** |
| `CM108` | Interfaces mit einem USB-Soundchip, der den Sender selbst schaltet; **GPIO** 3 passt meist |
| `CI-V` | Icom-Funkgeräte über ihr USB-Kabel; Adresse und Baudrate wie im Funkgerät eingestellt |

CI-V ist noch nicht an einem echten Funkgerät erprobt.

## Den Empfang einpegeln {#receive-level}

Davon hängt am meisten ab. Öffne die Eigenschaften noch einmal, Seite **Empfang**:

![Der Empfang ist gut eingepegelt](scene:soundmodem-reception)

1. Dreh die Rauschsperre am Funkgerät ganz auf.
2. Warte, bis eine Station sendet. **Letzter Frame** zeigt dann ihr Rufzeichen und ihren Pegel.
3. Stell den Aufnahmepegel im Betriebssystem oder am Interface so ein, dass dort -20 bis -6 dB steht und bei
   **Aussteuerung** »gut«.

Steigt **Frames beschädigt** schneller als **Frames empfangen**, stimmt der Pegel nicht, oder der Empfang ist zu schwach.

## Den Sender einpegeln {#transmit-level}

Zu laut ist schlimmer als zu leise: Ein verzerrtes Signal versteht niemand. Fang mit **Sendepegel** 50 an und regle die
Lautstärke der Soundkarte so weit hinunter, dass der Digipeater gerade noch zuverlässig antwortet. Am besten hört ein
Funkfreund mit einem zweiten Gerät zu.

Schalte alle Klangverbesserungen von Betriebssystem und Funkgerät aus, auch Kompressor und Rauschunterdrückung.

## Mit einem Testsignal einpegeln {#test-signals}

Kannst du den Hub messen, wähl das Soundmodem unter **Extras › Einstellungen › Geräte** und klicke auf **Kalibrieren**. Es
sendet das gewählte Signal eine Minute lang, mit **Stoppen** kürzer:

- `Mark`, `Space` oder den Wechsel zwischen beiden bei 300 und 1200 Bit/s,
- Wechselton oder Bitfehlertest bei 9600 Bit/s. Die Bitfehler zählt eine andere Station mit Paxon NT auf ihrer Seite
  **Empfang**.

## Die übrigen Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Fehlerkorrektur** | **keine** passt überall. `FX.25` hilft bei schwachem Signal und stört andere nicht; `IL2P` verstehen nur Stationen, die es auch benutzen. Empfangen wird immer alles. |
| **Kanal** | links oder rechts, wenn an der Soundkarte zwei Funkgeräte hängen |
| **TXDELAY** | Wartezeit, bis dein Sender wirklich sendet: 30 sind 300 Millisekunden. Kleinere Werte probierst du besser erst, wenn alles läuft. |
| **Persistenz**, **Slottime** | wie höflich Paxon auf eine freie Frequenz wartet; lass sie stehen |

## Es klappt nicht? {#trouble}

»Audiogerät … nicht gefunden«
:   Das Interface ist nicht angesteckt oder heißt nach dem Umstecken anders. Wähl es neu aus.

Der Pegel bleibt ganz unten
:   Falscher Eingang, oder das Betriebssystem erlaubt Paxon das Mikrofon nicht. Am Mac steht das in den Systemeinstellungen
    unter »Datenschutz & Sicherheit«, unter Windows bei »Datenschutz und Sicherheit«.

Ich höre andere, aber mein Sender geht nicht an
:   Die PTT stimmt nicht. Unter Linux braucht `CM108` das Recht, auf `/dev/hidraw*` zu schreiben, und serielle Schnittstellen
    die Gruppe [`dialout`](page:devices#serial-ports).

Mein Sender geht an, aber niemand antwortet
:   Meist ist der Ton zu laut. Mach ihn deutlich leiser und versuch es noch einmal.
