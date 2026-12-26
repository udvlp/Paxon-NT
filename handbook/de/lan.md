Wenn du Paxon nur an einem Rechner benutzt, brauchst du diese Seite nicht.

Hier geht es um zwei Rechner im selben Netz: Am *Funkrechner* hängt das Funkgerät. Am *Laptop* sitzt du. Danach zeigt
das Fenster am Laptop die Verbindungen, Konsolen und Stationen des Funkrechners, und was du tippst, geht dort über
Funk. Auf beiden muss Paxon installiert sein, am besten in derselben Version.

## Am Funkrechner {#radio-computer}

1. Klicke rechts in der Menüzeile auf den Namen des Rechners und wähle **Von anderen Rechnern erreichbar**.
2. Wähle auf der Seite **Zugang** die Einstellung **Im lokalen Netz** und klicke auf **Übernehmen**.
3. Darunter steht nun, unter welcher Adresse Paxon erreichbar ist, im Bild `192.0.2.34`. Schreib sie dir auf.

![Der Dialog »Von anderen Rechnern erreichbar« mit einem zugelassenen Laptop](scene:remote-access)

Erreichbar heißt noch nicht zugelassen. Jeder Rechner braucht seinen eigenen Zugang:

4. Klicke auf **Rechner zulassen**.
5. Gib dem Laptop einen Namen, zum Beispiel `laptop`, und klicke auf **Zulassen**.
6. Paxon zeigt die *Zugangszeile* des Laptops, als Text und als QR-Code. Klicke auf **Kopieren** und bring die Zeile auf
   den Laptop, etwa auf einem USB-Stick.

![Die Zugangszeile für den Laptop als QR-Code und als Text](scene:allow-computer)

::: warning
In der Zugangszeile steckt der Schlüssel zu deinem Paxon. Wer sie hat und dein Netz erreicht, kann unter deinem
Rufzeichen senden. Gib sie nur dem einen Rechner und lösch die Datei danach.
:::

## Am Laptop {#laptop}

1. Klicke rechts in der Menüzeile auf den Namen des Rechners und wähle **Anderen Rechner hinzufügen**.
2. Füge die Zeile bei **Zugangszeile** ein. Hast du sie gerade kopiert, steht sie schon drin. Paxon nimmt sie sofort
   auseinander; das Feld ist danach wieder leer.
3. Klicke auf **Von Hand** und trag bei **Adresse** die Adresse des Funkrechners ein: `192.0.2.34`. Ohne Relay
   steht sie nicht in der Zugangszeile.
4. Bei **Kurzname** kannst du dem Funkrechner einen Namen für die Menüzeile geben, zum Beispiel `funkpc`.
5. Klicke auf **OK**.

![Der Dialog »Anderen Rechner hinzufügen« mit der Adresse des Funkrechners](scene:add-computer)

Paxon prüft die Verbindung und wechselt zum Funkrechner. Rechts in der Menüzeile steht jetzt `funkpc` mit einer Weltkugel
statt des Bildschirms, und in den Konsolen siehst du, was dort zuletzt gelaufen ist. Beim nächsten Start verbindet sich
der Laptop von selbst wieder.

## Hin und her wechseln {#switch}

Ein Klick auf den Namen rechts in der Menüzeile öffnet die Liste der Rechner. Der erste Eintrag ist immer der, an dem du
sitzt. Beim Wechseln bleiben alle Verbindungen bestehen.

Am Funkrechner muss Paxon laufen, solange du vom Laptop aus arbeitest. Soll es auch ohne offenes Fenster weiterlaufen,
stellst du das im selben Dialog auf der Seite **Betrieb ohne Fenster** ein.

## Einen Rechner wieder aussperren {#block}

Öffne am Funkrechner **Von anderen Rechnern erreichbar**, wähle den Rechner unter **Zugelassene Rechner** und klicke
auf **Sperren**. Er wird sofort getrennt und kommt mit seiner Zugangszeile nicht wieder herein. Ist ein Laptop verloren
gegangen, mach das zuerst.

## Wenn es nicht geht {#trouble}

»Der andere Rechner ist nicht zu erreichen«
:   Läuft Paxon am Funkrechner, und stimmt die Adresse? Sonst blockiert meist seine Firewall: Sie muss TCP-Port 7040
    aus dem lokalen Netz durchlassen. Unter Windows erlaubst du Paxon den Zugriff in privaten Netzen, unter Linux mit
    ufw hilft `sudo ufw allow 7040/tcp`.

»Der andere Rechner kennt diesen Schlüssel nicht«
:   Der Laptop ist dort gesperrt oder inzwischen unter demselben Namen neu zugelassen. Lass ihn noch einmal zu und nimm
    die neue Zeile.

Gestern ging es noch
:   Der Router hat dem Funkrechner eine andere Adresse gegeben. Stell im Router ein, dass er immer dieselbe bekommt.

**OK** bleibt grau
:   Es fehlt noch etwas; der Text darüber sagt, was.
