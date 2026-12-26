Andere können auch dich anrufen: Solange Paxon läuft und dein Rufzeichen eingetragen ist, nimmt es Verbindungen an. Hier
steht, was der Anrufer dann sieht und wie du bestimmst, wer durchkommt.

## Was passiert {#what-happens}

Ruft dich jemand, nimmt Paxon an und legt die Verbindung auf den nächsten freien Kanal. Es spielt einen Klang, und wenn
Paxon gerade nicht vorn ist, zeigt dein System einen Hinweis. Der Anrufer bekommt deine Begrüßung; danach schreibst du mit
ihm wie bei jeder Verbindung.

Ist kein Kanal mehr frei, sagt Paxon dem Anrufer das und trennt. Verbindungen, die du selbst aufbaust, brauchen ebenfalls
einen freien Kanal; stell bei viel Betrieb unter **Extras › Einstellungen › Allgemein** mehr davon ein.

## Annehmen, ignorieren, abweisen {#firewall}

Auf derselben Seite steht unter **Firewall** das Feld **Ankommende Verbindungen**:

![Die Seite »Allgemein« der Einstellungen](scene:incoming)

| Einstellung | Was der Anrufer merkt |
|---|---|
| **annehmen** | Er wird verbunden. So ist es ab Werk. |
| **ignorieren** | Nichts. Sein Programm versucht es eine Weile und gibt auf. |
| **abweisen** | Er bekommt sofort ein »Besetzt«. |

Mit der Firewall deines Betriebssystems hat das nichts zu tun: Hier geht es nur um Rufzeichen.

## Ausnahmen für einzelne Stationen {#per-station}

Eine Station kann ihre eigene Regel haben. Sie geht der allgemeinen vor.

1. Wähle **Extras › Stationen** und links die Station. Fehlt sie, trägt **Hinzufügen** sie ein.
2. Setz auf der Seite **Allgemein** das Häkchen bei **Firewall**.
3. Wähle darunter, was mit ihren Anrufen geschieht.

Ein Eintrag ohne SSID, also `DL2ABC`, gilt für alle SSIDs dieser Station, solange `DL2ABC-7` keinen eigenen Eintrag hat. So
kannst du alle abweisen und nur deine Freunde annehmen, oder umgekehrt.

## Die Begrüßung {#greeting}

Unter **Extras › Einstellungen › Texte** wählst du oben den Text **Begrüßung** und schreibst, was jeder Anrufer zuerst
liest. Halt ihn kurz, über Funk kostet jede Zeile Zeit. `%n` setzt Paxon als Namen des Anrufers ein, wenn er in deiner
[Stationsdatenbank](page:stations) steht, sonst als sein Rufzeichen.

```
Hallo %n, hier ist Anna in Musterstadt. Klingeln mit //ring
```

Der Text **Begrüßung (abwesend)** geht hinaus, während Paxon ohne Fenster im Hintergrund läuft. Lässt du ihn leer, gilt
auch dann die normale Begrüßung.

## Was Anrufer bei dir können {#remote}

Mit Zeilen wie `//help` oder `//ring` kann ein Anrufer Paxon selbst etwas fragen oder dich an den Rechner rufen. Was
erlaubt ist, bestimmst du: [Fernsteuerbefehle](page:remote-commands).

::: tip
Ein Klang für den Anruf eines bestimmten Freundes? Den stellst du bei seinem Eintrag unter **Extras › Stationen** auf der
Seite **Klänge** ein.
:::
