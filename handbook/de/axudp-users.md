Der AXUDP-Userzugang nimmt Stationen von beliebigen Adressen an, ohne dass sie eingetragen sind: für einen Digipeater, den Benutzer
über Internet oder HAMNET erreichen. Eine Strecke zu einer festen Gegenstation ist dagegen ein Gerät [AXUDP](page:axudp).

## Geeignete Gegenstationen {#hardware}

Jedes Programm, das AXUDP mit Prüfsumme (FCS) sendet und Antworten auf demselben UDP-Port empfängt, zum Beispiel:

| Software der Gegenstation | Dort einzutragen |
|---|---|
| Paxon NT | ein Gerät [AXUDP](page:axudp) mit Adresse und UDP-Port des Zugangs, Keepalive eingeschaltet |

Der Zugang ist bisher nur mit Paxon NT erprobt.

## Voraussetzungen {#needs}

- eine feste Adresse oder ein dynamischer DNS-Name,
- im Router eine Portweiterleitung des lokalen UDP-Ports auf den Rechner, dazu eine Freigabe in dessen Firewall.

Die Benutzer brauchen beides nicht: Antworten gehen an die Adresse und den Port, von denen ihr letzter Frame kam, und passieren so
ihren Router.

## Einrichten {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AXUDP-Userzugang`.
2. Der lokale Port bleibt 10093, sofern nichts anderes vereinbart ist.
3. Klicke auf **OK** und dann auf **Übernehmen**.
4. Gib den Benutzern Adresse, UDP-Port und Rufzeichen des Digipeaters bekannt.

Je lokalem UDP-Port ist ein Userzugang möglich. AXUDP-Geräte mit fester Gegenstation dürfen denselben Port benutzen: Was von einer
ihrer Adressen kommt, geht an ihr Gerät, alles andere an den Userzugang.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Lokaler UDP-Port** | Empfangsport, den die Benutzer als Zielport eintragen |
| **Frames zwischen diesen Stationen auch direkt weitergeben** | Frames an ein bekanntes Rufzeichen gehen zusätzlich ohne Umweg an dessen Station; ohne diese Einstellung hören die Benutzer nur den Digipeater |

::: since 4.0.4074
Stationen können sich dort auch mit Rufzeichen und Passwort anmelden: [Anmeldung am AXUDP-Userzugang](page:paxnet-ports#login).
:::

## Zuordnung der Rufzeichen {#calls}

Zu jedem Rufzeichen mit SSID merkt sich Paxon Adresse und Port des letzten Frames. Es zählt die Station, die ihn gesendet hat: der letzte
Digipeater mit gesetztem H-Bit, sonst der Absender.

| Frame | Geht an |
|---|---|
| an ein bekanntes Rufzeichen | dessen letzte Adresse |
| SSID unbekannt | alle Stationen desselben Rufzeichens mit anderer SSID |
| UI-Frame an ein unbekanntes Rufzeichen, etwa eine Bake | alle Stationen mit einem Lebenszeichen in den letzten 15 Minuten |
| anderer Frame an ein unbekanntes Rufzeichen | niemanden |

- Lebenszeichen ist jedes Datagramm, auch ein leeres Keepalive.
- Nach 24 Stunden ohne Lebenszeichen ist eine Station vergessen. Einen Neustart übersteht die Zuordnung.
- Es bleiben höchstens 1000 Stationen gespeichert, je IP-Adresse 32; danach entfallen die am längsten stillen.
- Während einer Verbindung wechselt ein Rufzeichen seine Adresse erst, wenn die alte 60 Sekunden still war.

## Fehlersuche {#trouble}

**Bereit**, aber keine Station bekannt
:   Es kommt nichts an: Portweiterleitung, Firewall und die Angaben bei den Benutzern prüfen.

Connect zu einem Benutzer bleibt ohne Antwort
:   Bekannt wird er erst durch einen eigenen Frame, zum Beispiel einen Connect oder eine Bake. Ohne Keepalive schließt sein Router
    den Weg nach kurzer Zeit wieder.

»Ein anderes Gerät ist dort schon der Userzugang«
:   Zwei Userzugänge haben denselben lokalen UDP-Port.

::: warning
AXUDP kennt keine Authentifizierung. Ohne Anmeldung kann am Userzugang jeder unter jedem Rufzeichen senden und dessen Frames erhalten. Vergib dort
keine Rechte allein nach dem Rufzeichen.
:::
