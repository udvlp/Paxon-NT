Diese Seite beschreibt den abgesetzten Betrieb im lokalen Netz. Geräte und Verbindungen laufen auf dem *Funkrechner*, bedient werden
sie von einem zweiten Rechner aus, hier dem *Laptop*. Auf beiden ist Paxon installiert, möglichst in derselben Version.

## Funkrechner einrichten {#radio-computer}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Von anderen Rechnern erreichbar**.
2. Wähle auf der Seite **Zugang** die Einstellung **Im lokalen Netz** und klicke auf **Übernehmen**.
3. Notiere die darunter angezeigte Adresse, im Bild `192.0.2.34`. Eine andere Adresse oder ein anderer Port als 7040 lässt sich unter
   **Mehr** einstellen.

![Der Dialog »Von anderen Rechnern erreichbar« mit einem zugelassenen Laptop](scene:remote-access)

Jeder zugreifende Rechner benötigt einen eigenen Schlüssel:

4. Klicke auf **Rechner zulassen**.
5. Vergib einen Namen, zum Beispiel `laptop`, und klicke auf **Zulassen**.
6. Übertrag die angezeigte *Zugangszeile* mit **Kopieren** auf den Laptop.

![Die Zugangszeile für den Laptop als QR-Code und als Text](scene:allow-computer)

::: warning
Die Zugangszeile enthält den Schlüssel. Wer sie besitzt und das Netz erreicht, kann unter deinem Rufzeichen senden. Übertrag sie auf
sicherem Weg und lösch Kopien danach.
:::

## Laptop einrichten {#laptop}

1. Klicke rechts in der Menüzeile auf den Rechnernamen und wähle **Anderen Rechner hinzufügen**.
2. Füg die Zeile unter **Zugangszeile** ein; aus der Zwischenablage übernimmt Paxon sie selbst. Das Feld wird nach der Auswertung
   geleert.
3. Klicke auf **Von Hand** und trag unter **Adresse** die Adresse des Funkrechners ein: `192.0.2.34`. Ohne Relay ist sie nicht in
   der Zugangszeile enthalten.
4. **Kurzname** legt die Bezeichnung in der Menüzeile fest, zum Beispiel `funkpc`; leer gilt der Name des anderen Rechners.
5. Klicke auf **OK**.

![Der Dialog »Anderen Rechner hinzufügen« mit der Adresse des Funkrechners](scene:add-computer)

Paxon prüft die Verbindung. Kommt sie nicht zustande, nennt der Dialog den Grund und fügt den Rechner auf Wunsch trotzdem hinzu.

Paxon wechselt zum Funkrechner. In der Menüzeile steht `funkpc` mit einer Weltkugel, die Konsolen zeigen den dortigen Verlauf. Beim
nächsten Start stellt der Laptop die Verbindung selbst wieder her.

## Zwischen Rechnern wechseln {#switch}

Ein Klick auf den Rechnernamen öffnet die Liste; der erste Eintrag ist der eigene Rechner. Bestehende Funkverbindungen bleiben beim
Wechsel erhalten.

Paxon muss auf dem Funkrechner laufen; für den Betrieb ohne geöffnetes Fenster siehe [Betrieb ohne Fenster](page:without-window). Dateien,
mehrere Fenster und Verbindungsabbrüche behandelt [Arbeiten am anderen Rechner](page:working-remotely).

## Zugang sperren {#block}

Wähle auf dem Funkrechner unter **Zugelassene Rechner** den Eintrag und klicke auf **Sperren**. Die Verbindung wird sofort getrennt
und der Schlüssel ungültig. Bei Verlust eines Rechners sollte das umgehend geschehen.

## Fehlersuche {#trouble}

»Der andere Rechner ist nicht zu erreichen«
:   Prüfe, ob Paxon auf dem Funkrechner läuft und die Adresse stimmt. Seine Firewall muss TCP-Port 7040 aus dem lokalen Netz
    zulassen, unter Linux mit ufw durch `sudo ufw allow 7040/tcp`, unter Windows durch die Freigabe in privaten Netzwerken.

»Der andere Rechner kennt diesen Schlüssel nicht«
:   Der Zugang ist gesperrt oder unter demselben Namen neu erteilt worden. Lass den Rechner erneut zu und verwende die neue
    Zugangszeile.

Die Verbindung gelingt nach einiger Zeit nicht mehr
:   Der Funkrechner hat per DHCP eine andere Adresse erhalten. Richte im Router eine feste Zuordnung ein.

**OK** ist grau
:   Der Text darüber nennt die fehlende Angabe.
