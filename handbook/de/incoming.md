Paxon nimmt Verbindungen an alle eigenen Rufzeichen an. Diese Seite beschreibt den Ablauf, die Filterung nach Rufzeichen und die
Begrüßung.

## Ablauf {#what-happens}

Eine ankommende Verbindung belegt den nächsten freien Kanal. Paxon spielt den eingestellten Klang, zeigt im Hintergrund eine
Benachrichtigung und sendet die Begrüßung.

Ist kein Kanal frei, teilt Paxon das dem Anrufer mit und trennt. Abgehende Verbindungen benötigen ebenfalls einen freien Kanal;
die Zahl der Kanäle steht unter **Extras › Einstellungen › Allgemein**.

## Annehmen, ignorieren, abweisen {#firewall}

Auf derselben Seite legt **Ankommende Verbindungen** im Bereich **Firewall** das allgemeine Verhalten fest:

![Die Seite »Allgemein« der Einstellungen](scene:incoming)

| Einstellung | Verhalten |
|---|---|
| **annehmen** | Verbindung wird angenommen (Vorgabe) |
| **ignorieren** | keine Antwort; der Anrufer läuft in seinen Timeout |
| **abweisen** | Antwort mit `DM`, der Anrufer erhält »Besetzt« |

Gefiltert wird ausschließlich nach Rufzeichen, unabhängig von der Firewall des Betriebssystems.

## Ausnahmen für einzelne Stationen {#per-station}

Ein Eintrag in der Stationsdatenbank hat Vorrang vor der allgemeinen Einstellung.

1. Wähle unter **Extras › Stationen** die Station oder leg sie mit **Hinzufügen** an.
2. Aktiviere auf der Seite **Allgemein** die Option **Firewall**.
3. Wähle darunter das Verhalten.

Ein Eintrag ohne SSID gilt für alle SSIDs, für die kein eigener Eintrag besteht. So lässt sich zum Beispiel allgemein abweisen
und nur ausgewählten Stationen der Zugang erlauben.

## Begrüßung {#greeting}

Der Text **Begrüßung** unter **Extras › Einstellungen › Texte** wird nach dem Verbindungsaufbau gesendet. `%n` steht für den
Namen aus der [Stationsdatenbank](page:stations), ersatzweise für das Rufzeichen.

```
Hallo %n, hier ist Anna in Musterstadt, JO40. Rufen mit //ring
```

**Begrüßung (abwesend)** wird gesendet, solange Paxon im Hintergrund läuft und kein Fenster, auch keines auf einem anderen Rechner, und kein
Paxon Remote verbunden ist. Ist der Text leer, gilt auch dann die normale Begrüßung.

## Fernsteuerung {#remote}

Mit Befehlen wie `//help` oder `//ring` kann der Anrufer Informationen abrufen oder dich an den Rechner rufen. Welche Befehle
zugelassen sind, steht unter [Fernsteuerbefehle](page:remote-commands).

::: tip
Einen eigenen Klang für eine bestimmte Station stellst du unter **Extras › Stationen** auf der Seite **Klänge** ein.
:::
