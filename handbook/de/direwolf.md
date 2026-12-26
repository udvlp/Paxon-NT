Dire Wolf ist ein Programm, das aus der Soundkarte ein Modem macht. Läuft es bei dir schon, etwa für APRS, verbindet sich Paxon
damit, auch auf einem anderen Rechner.

Willst du nur eine Soundkarte benutzen, brauchst du kein zweites Programm: Paxon hat selbst ein
[Soundmodem](page:soundmodem).

## Geeignete Programme {#hardware}

Dieses Gerät spricht KISS über TCP. Das können auch andere:

| Programm | TCP-Port |
|---|---|
| Dire Wolf | 8001 |
| SoundModem von UZ7HO | 8100, erst in seinen Einstellungen einschalten |
| QtSoundModem | steht in seinen Einstellungen |
| `ser2net` mit einem KISS-TNC an einem anderen Rechner | der, den du dort festlegst |

Gebaut ist es für Dire Wolf. Mit einem echten Dire Wolf und den anderen ist es noch nicht erprobt.

## Was du brauchst {#needs}

- das Programm, eingerichtet und mit deinem Funkgerät erprobt,
- Adresse oder Namen des Rechners, auf dem es läuft, und seinen TCP-Port.

## Anlegen in Paxon {#setup}

![Die Eigenschaften eines Direwolf-Geräts](scene:direwolf)

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `Direwolf`.
2. Läuft Dire Wolf auf diesem Rechner, lass bei **Rechner** `localhost` stehen. Sonst trag Adresse oder Namen ein.
3. Hat Dire Wolf mehrere Funkkanäle, wähl den Kanal mit **KISS-Port**: 0 ist der erste.
4. Klicke auf **OK** und dann auf **Übernehmen**.

Der Status wird **Bereit** und nennt ab Dire Wolf 1.7 dessen Version. Solange Dire Wolf nicht läuft, versucht es Paxon alle
fünf Sekunden neu.

## Dire Wolf von Paxon starten lassen {#start}

1. Setz den Haken bei **Direwolf starten, wenn er auf diesem Rechner nicht läuft**.
2. Lass **Programm** auf `direwolf`, wenn dein System es unter diesem Namen findet. Sonst trag den ganzen Pfad ein.
3. Gib unter **Konfigurationsdatei** deine `direwolf.conf` an.

Unter Windows bekommt Dire Wolf ein eigenes Konsolenfenster. Es läuft weiter, wenn du Paxon beendest. Stürzt es ab, startet
Paxon es wieder, höchstens einmal in der Minute.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **Parameter an TNC senden** | Ohne Haken gelten TXDELAY und die anderen Zeiten aus `direwolf.conf`, mit Haken die von hier. |
| **TXDELAY** | Wartezeit nach dem Einschalten des Senders, 30 sind 300 Millisekunden |

## Es klappt nicht? {#trouble}

Das Gerät wird nicht bereit
:   Läuft das Programm, und stimmt der Port? Bei Dire Wolf steht er in `direwolf.conf` hinter `KISSPORT`. Auf einem anderen
    Rechner muss dessen Firewall den Port hereinlassen.

Dire Wolf startet nicht
:   Trag den ganzen Pfad des Programms ein. Starte es einmal von Hand mit derselben Konfigurationsdatei; dann siehst du, was
    ihm fehlt.

Ich höre andere, aber mein Sender geht nicht an
:   Den Sender schaltet Dire Wolf. Prüf in `direwolf.conf` die Zeile `PTT`.
