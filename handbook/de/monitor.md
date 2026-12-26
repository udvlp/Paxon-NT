Der Monitor zeigt, was auf deinen Funkkanälen wirklich geschieht: jedes Paket, das du sendest, und jedes, das du hörst. Hier
lernst du, seine Zeilen zu lesen, und wie du nur siehst, was dich interessiert.

Er läuft immer unten im Fenster mit. `F12` oder ein Klick auf **Monitor** in der Kanalleiste zeigt ihn groß.

![Der Monitor, darunter die gehörten Stationen](scene:monitor)

## Eine Zeile lesen {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Teil | Bedeutung |
|---|---|
| `000` | der Funkkanal: `0` ist das erste [Gerät](page:devices) deiner Liste, `00` dessen erster Anschluss |
| `DL2ABC-7 > DB0ABC` | wer an wen sendet |
| `v DB0XYZ*` | der Weg; der Stern sagt, dass `DB0XYZ` das Paket schon weitergereicht hat |
| `I21` | was für ein Paket, hier Text mit seinen Nummern |
| `^` | Frage oder Antwort, für den Anfang unwichtig |

Darunter steht in Grün der Inhalt. Blau ist, was du hörst, Rot, was du selbst sendest.

## Was die Pakete bedeuten {#types}

| Kürzel | Bedeutung |
|---|---|
| `SABM` | »Ich möchte mich verbinden.« |
| `UA` | »Einverstanden«, auch beim Trennen |
| `DM` | »Nein«, oder »Mit dir bin ich nicht verbunden« |
| `DISC` | »Ich trenne.« |
| `I` | Text, mit eigener Nummer und der Nummer des nächsten erwarteten Pakets |
| `RR` | »Alles bis hierher angekommen.« |
| `RNR` | »Bitte warten, ich komme nicht nach.« |
| `REJ` | »Da fehlt etwas, schick es ab hier noch einmal.« |
| `UI` | Text an alle, ohne Verbindung: Baken, APRS |

Siehst du oft `REJ` oder dieselbe `I`-Nummer mehrmals, gehen Pakete verloren. Siehst du auf dein `SABM` nie eine blaue
Zeile, hört dich niemand.

Steht am Ende noch `NET/ROM`, `FLEXNET` oder `IP`, unterhalten sich Digipeater untereinander. APRS-Pakete übersetzt Paxon in
eine lesbare Zeile mit Position, Wetter oder Nachricht.

## Nur zeigen, was dich angeht {#filter}

Unter **Extras › Einstellungen › Monitor** nimmst du heraus, was stört, zum Beispiel die Bestätigungen mit **Status** oder
den Text mit **Inhalt**. Das Beispiel daneben zeigt gleich die Wirkung.

**Nur Rufzeichen**
:   Nur Pakete von oder an diese Stationen. Mehrere trennst du mit Leerzeichen, `DG1*` steht für alle, die so beginnen. Ohne
    SSID sind alle SSIDs gemeint.

**Nur Kanal**
:   Nur dieser Funkkanal. **Alle Kanäle** hebt es wieder auf.

Ist ein Filter gesetzt, steht er in der Statuszeile des Monitors. Wundert dich ein leerer Monitor, sieh zuerst dort nach.

## Aufzeichnen {#record}

**Datei › Monitor aufzeichnen** schreibt alle Pakete in eine Datei für das Programm
[Wireshark](https://www.wireshark.org/), ungefiltert und mit genauer Zeit. Noch einmal gewählt, endet die Aufzeichnung. Das
hilft, wenn du mit einem Sysop zusammen einen Fehler suchst.

Nur den sichtbaren Text schreibt **Datei › Speichern** mit, während der Monitor gewählt ist.

::: warning
Eine Aufzeichnung enthält auch die Gespräche anderer. Gib sie nur an Leute weiter, denen du das zutraust.
:::
