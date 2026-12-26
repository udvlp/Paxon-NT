Mit 6PACK hängen bis zu sieben TNCs an einer einzigen seriellen Schnittstelle, und Paxon steuert ihren Sender genauer als mit
KISS. Du brauchst es, wenn deine TNCs mit 6PACK laufen, so wie früher unter FlexNet mit `6pack.dll`.

## Geeignete Geräte {#hardware}

| Gerät | Hinweis |
|---|---|
| TNC2, zum Beispiel TNC2C und TNC2H | mit dem EPROM `6pack.bin` der FlexNet-Gruppe; ab Werk haben sie es nicht |
| TNC3S | mit 6PACK-Software. Seine beiden Modems sind zwei Geräte in Paxon. So erprobt. |
| Quansheng UV-K5 V3 | mit seiner 6PACK-Firmware; besser als [`PR430`](page:pr430#uv-k5), dann stellt Paxon auch die Frequenz |

Für den Transceiver PR430 gibt es ein [eigenes Gerät](page:pr430).

## Was du brauchst {#needs}

- einen oder mehrere TNCs mit 6PACK in ihrem EPROM,
- eine serielle Schnittstelle oder einen USB-Adapter,
- die Baudrate der TNCs, bei allen dieselbe.

Ein einzelner TNC wird angeschlossen wie jeder andere. Mehrere hängen in einem *Ring*: Der Rechner sendet an den ersten, jeder
sendet an den nächsten und der letzte zurück an den Rechner. Wie die Kabel dafür aussehen, steht im Handbuch der TNCs.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `6PACK`.
2. Wähle die **Schnittstelle** und die **Baudrate**.
3. Trag die **TNC-Nummer** ein. Der erste TNC im Ring hat die 0, ein einzelner auch.
4. Klicke auf **OK**.
5. Leg für jeden weiteren TNC ein eigenes Gerät an, mit derselben Schnittstelle, derselben Baudrate und der nächsten Nummer.
6. Klicke auf **Übernehmen**.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **TNC-Nummer** | der Platz im Ring, 0 bis 6 |
| **TXDELAY** | Wartezeit nach dem Einschalten des Senders, 25 sind 250 Millisekunden |
| **Persistenz**, **Slottime** | wie höflich Paxon auf eine freie Frequenz wartet; 63 und 10 passen fast immer |
| **Vollduplex** | sendet, ohne auf eine freie Frequenz zu warten. Nur wenn du auf einer anderen Frequenz sendest, als du hörst. |

## Kalibrieren {#calibrate}

Zum Einstellen des Hubs sendet der TNC ein Testsignal: Wähl unter **Extras › Einstellungen › Geräte** das Gerät und klicke auf
**Kalibrieren**. Eine Minute lang geht der Sender viermal für etwa 15 Sekunden an, mit **Stoppen** ist früher Schluss.

::: tip
Sende dabei in eine Kunstantenne oder auf einer freien Frequenz.
:::

## Prüfen {#check}

Der Status ist **Bereit**. Weil jeder TNC meldet, ob er etwas hört, merkt Paxon hier, anders als bei KISS, wenn einer fehlt.

## Es klappt nicht? {#trouble}

»TNC antwortet nicht«
:   Prüf Strom, Kabel und Baudrate. Im Ring genügt ein TNC ohne Strom, und alle schweigen. Der TNC muss 6PACK können und
    darauf eingestellt sein.

»… von einem anderen Gerät mit anderen Einstellungen belegt«
:   Zwei Geräte an derselben Schnittstelle haben verschiedene Baudraten. Stell alle gleich ein.

Ich höre andere, aber mein Sender geht nicht an
:   Der TNC meldet eine belegte Frequenz. Dreh die Rauschsperre zu, bis seine Lampe für Empfang ausgeht, wenn niemand sendet.
