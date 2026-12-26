Mit AXUDP reisen die Pakete statt über Funk durch das Internet oder durch HAMNET, das Netz der Funkamateure. Du brauchst kein
Funkgerät, nur einen Digipeater oder Funkfreund, der dich bei sich einträgt.

## Geeignete Gegenstationen {#hardware}

AXUDP können die meisten Programme für Digipeater und einige für Funkamateure zu Hause:

| Programm der Gegenstation | Hinweis |
|---|---|
| (X)NET | erprobt mit 1.39 |
| LinBPQ und BPQ32 | erprobt; der Betreiber trägt dich in seiner Liste `MAP` ein |
| FlexNet32 | erprobt, mit seinem Treiber für AXUDP |
| `ax25ipd` unter Linux | |
| Paxon NT und Paxon 3 | zwei Funkfreunde direkt miteinander, ohne Digipeater |

## Was du brauchst {#needs}

Schreib dem Betreiber des Digipeaters und tauscht aus:

| Du bekommst von ihm | Er bekommt von dir |
|---|---|
| die Adresse, zum Beispiel `axudp.example.org` | dein Rufzeichen |
| den UDP-Port, oft 10093 | deinen UDP-Port, wenn er danach fragt |
| | deine Adresse, wenn sie fest ist |

Hast du zu Hause keine feste Adresse, hilft ein Anbieter für dynamische Namen (DynDNS). Viele Digipeater kommen auch ohne aus;
frag den Betreiber.

## Anlegen in Paxon {#setup}

1. Wähle **Extras › Einstellungen › Geräte**, klicke auf **Hinzufügen** und wähle `AXUDP`.
2. Trag bei **Gegenstation (Adresse oder Name)** die Adresse ein und daneben ihren Port.
3. Lass den lokalen Port auf 10093, wenn nichts anderes vereinbart ist.
4. Gib dem Gerät eine Bezeichnung, am besten das Rufzeichen des Digipeaters. Sie steht später im Dialog **Verbinden**.
5. Klicke auf **OK** und dann auf **Übernehmen**.

![Die Eigenschaften eines AXUDP-Geräts](scene:axudp)

Jetzt ruf den Digipeater, wie unter [Die erste Verbindung](page:first-connection) beschrieben.

## Router und Firewall {#router}

Paxon meldet sich alle 25 Sekunden kurz bei der Gegenstation. Damit bleibt der Weg durch deinen Router offen, und meistens musst
du nichts weiter tun.

![Zwei Rechner hinter Routern, und wo welche Adresse hingehört](drawing:axudp)

Soll dich die Gegenstation auch erreichen, wenn dein Router den Weg vergessen hat, richte dort eine *Portfreigabe* ein:
UDP-Port 10093 an deinen Rechner. Fragt die Firewall deines Rechners, ob Paxon Verbindungen annehmen darf, erlaube es.

## Mehrere Gegenstationen {#several}

Leg für jede ein eigenes Gerät an. Alle dürfen denselben lokalen Port benutzen; Paxon unterscheidet sie an der Adresse, von der
ein Paket kommt.

## Einstellungen {#settings}

| Einstellung | Bedeutung |
|---|---|
| **UDP-Port der Gegenstation** | wohin Paxon sendet |
| **Lokaler UDP-Port** | wo Paxon empfängt; den trägt die Gegenstation bei sich ein |
| **Keepalive-Intervall in Sekunden (0 = aus)** | wie oft Paxon den Weg durch den Router offen hält |

## Es klappt nicht? {#trouble}

»Bereit«, aber niemand antwortet
:   »Bereit« heißt hier nur, dass Paxon senden kann. Sieh in den Monitor: Kommen nur rote Zeilen, hat die Gegenstation dich
    nicht eingetragen, mit einer alten Adresse oder dem falschen Port.

»Adresse … nicht gefunden«
:   Der Name ist falsch geschrieben, oder das Internet fehlt gerade.

»Ein anderes Gerät hat schon die Gegenstation …«
:   Zwei Geräte haben dieselbe Adresse und denselben lokalen Port. Entferne eins.

»Datagramme mit falscher Prüfsumme (FCS) verworfen«
:   An deinem Port kommt etwas an, das kein AXUDP ist. Gelegentlich ist das harmlos.

::: warning
AXUDP prüft kein Passwort. Paxon nimmt nur Pakete von der eingetragenen Adresse an, aber Adressen lassen sich fälschen. Trag nur
Gegenstationen ein, die du kennst.
:::
