Messages et pannes fréquentes avec leurs causes. Ce qui est propre à un périphérique figure à la fin de sa page.

## Démarrage du programme {#start}

« Paxon ne peut pas démarrer (…) »
:   La cause figure entre parenthèses. **Ouvrir le journal** montre les messages précédents, **Réessayer** relance le démarrage. Si aucun
    des deux n’aide, créez un [paquet de diagnostic](page:backup#diagnosis) et [signalez l’erreur](page:help#report).

« L’installation de Paxon est incomplète : … est absent. »
:   La fenêtre a besoin d’un second programme dans le même dossier. Il n’a pas été décompressé ou déplacé avec elle, ou un antivirus l’a
    supprimé. [Réinstallez](page:install) Paxon.

« Le dossier de données … est déjà utilisé »
:   Un autre Paxon utilise le même dossier, par exemple dans la session d’un autre utilisateur ou avec un second fichier de paramètres
    dans le même dossier. Arrêtez-le, ou placez le second [fichier de paramètres](page:reference#command-line) dans un dossier à part.

« Paxon tourne déjà sur cet ordinateur dans une version plus récente »
:   Deux versions sont installées sur l’ordinateur, par exemple une ancienne AppImage à côté d’un paquet. Lancez la plus récente ou
    [mettez à jour](page:updates) la plus ancienne.

Paxon démarre sans vos paramètres
:   Le fichier de paramètres n’était pas lisible. Paxon l’a mis de côté sous le nom `paxon.toml.broken` et repart des valeurs par défaut.
    Restaurez une [sauvegarde](page:backup#restore), ou corrigez le fichier et rendez-lui son nom pendant que Paxon est arrêté.

## Établissement d’une connexion {#connecting}

**Connexion...** sans résultat
:   Le `SABM` reste sans réponse. Vérifiez dans le [moniteur](page:monitor) si vous recevez la station distante, puis la fréquence, le
    décalage, l’indicatif avec son SSID, le PTT et l’excursion.

« Liaison coupée. Déconnecté de … »
:   Les essais sont épuisés, car la station distante n’acquittait plus.

« Occupé. Déconnecté de … »
:   La station distante a refusé avec `DM` : aucun canal libre, SSID inconnu ou accès bloqué.

« Aucun périphérique n’est disponible. »
:   Aucun périphérique n’est enregistré sous **Outils › Paramètres › Périphériques**, voir [Choix du périphérique](page:choose-device).

« Tous les canaux sont occupés. »
:   Coupez une connexion ou augmentez le nombre de **Canaux** sous **Outils › Paramètres › Général**.

« Aucun SSID n’est disponible. »
:   Des connexions avec cette station distante existent déjà sous tous les SSID autorisés. Autorisez-en d’autres pour l’indicatif.

## Périphériques {#devices}

La cause figure sous **Outils › Paramètres › Périphériques** dans la colonne **État**.

« Aucun port série indiqué »
:   Choisissez le port série dans les **Propriétés**.

« COM3 : … » ou « /dev/ttyUSB0 : … »
:   Le port ne peut pas être ouvert ; le message du système d’exploitation suit. Soit il n’existe pas, soit un autre programme l’occupe
    (Windows : « Accès refusé »), soit, sous Linux, le [droit d’accès](page:devices#serial-ports) manque.

« Le TNC ne répond pas »
:   Vérifiez l’alimentation, le câble, le débit, et si le type de périphérique correspond au firmware du TNC.

« … : utilisé par un autre périphérique avec d’autres paramètres »
:   Deux périphériques utilisent le même port avec des débits ou un contrôle RTS/CTS différents.

« Périphérique audio … introuvable »
:   La carte son manque ou porte un autre nom, voir [Soundmodem](page:soundmodem#trouble).

« Aucune station distante indiquée », « Adresse … introuvable »
:   Vérifiez l’adresse du périphérique [AXUDP](page:axudp#trouble).

« Le serveur ne répond pas (vérifier l’utilisateur et le mot de passe) »
:   Le serveur [AGWPE](page:agwpe#trouble) ne fonctionne pas ou exige une identification.

« KISS sur TCP » ne devient pas prêt
:   Dire Wolf ne fonctionne pas, ou son `KISSPORT` ne correspond pas au port indiqué, voir [KISS sur TCP](page:direwolf#trouble).

## Utilisation {#daily}

Les lettres accentuées s’affichent mal
:   Changez pour la connexion **Connexion › Jeu de caractères**, voir [Jeu de caractères](page:reading-writing#charset).

Votre propre texte apparaît en double
:   La station distante renvoie un écho. Désactivez **Connexion › Écho local**.

Le moniteur reste vide
:   Vérifiez le filtre dans sa barre d’état, puis le squelch, le niveau et le port du périphérique.

`//help` reste sans réponse
:   La station distante est classée comme BBS ou digipeater. Réglez son type sur **Terminal**, voir [Stations](page:stations#general).

Un fichier n’est pas reçu
:   Voir [Recevoir des fichiers](page:receive-files#trouble).

Sous Linux, la fenêtre est trop petite ou trop grande
:   Sous Wayland, la mise à l’échelle de l’écran s’applique ; sous X11, la résolution des polices `Xft.dpi` du bureau (120 correspond à
    125 %, 192 à 200 %), sinon 100 %. La variable d’environnement `WINIT_X11_SCALE_FACTOR` fixe le facteur, par exemple `2` ; avec
    `randr`, il suit la taille de l’écran. `paxon.log` indique le facteur et son origine.

## Questions générales {#questions}

Utilisation en parallèle avec Paxon 3
:   Les deux programmes peuvent être installés et fonctionner en même temps, mais pas utiliser le même port. Voir [Passer de Paxon 3 à
    Paxon NT](page:from-paxon3).

Licence
:   Paxon NT est un logiciel libre, le code source se trouve sur [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   Le processus qui gère les périphériques et les connexions. Il démarre et se termine avec le programme.

Transmission de données vers Internet
:   Seulement par des périphériques comme [AXUDP](page:axudp), lors de la recherche de [nouvelles versions](page:updates#automatic) et,
    s’il est configuré, vers un [Paxon sur un autre ordinateur](page:remote-overview). C’est votre navigateur qui ouvre le manuel.

Appareils mobiles
:   L’app Paxon Remote pilote un Paxon sur un autre ordinateur.

Paxon dans le navigateur
:   La fenêtre fonctionne aussi dans le navigateur d’un ordinateur et pilote alors un Paxon sur un autre ordinateur ; voir
    [La fenêtre dans le navigateur](page:browser).

## Abréviations {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying. L’AFSK commute des fréquences BF (300 et 1200 bit/s), la FSK selon G3RUH directement la porteuse (9600
    bit/s).

DAMA
:   Demand Assigned Multiple Access : le digipeater attribue le canal aux stations par polling.

DCD
:   Data Carrier Detect, la détection d’un canal occupé.

FEC
:   Correction d’erreurs sans voie de retour, en packet radio FX.25 et IL2P.

FRACK, T1
:   Durée d’attente d’un acquittement avant la répétition.

HAMNET
:   Réseau IP des radioamateurs sur leurs propres liaisons radio.

Maxframe
:   Nombre maximal de trames I non acquittées.

Persistance, slottime
:   Accès au canal selon la p-persistance : quand le canal est libre, on émet avec la probabilité (persistance + 1) / 256, sinon la
    décision est reprise après un slottime.

SRTT
:   Smoothed Round Trip Time, temps aller-retour lissé ; Paxon en déduit T1.

TXDELAY, TXTAIL
:   Délai entre le passage en émission et la première trame, délai après la dernière.

## Signaler une erreur {#report}

1. Notez la version affichée sous **Info › À propos**.
2. Sous **Fichier › Sauvegarde**, enregistrez un [paquet de diagnostic](page:backup#diagnosis).
3. Décrivez sur [GitHub](https://github.com/udvlp/Paxon-NT/issues) le déroulement, le comportement attendu et le comportement constaté,
   ainsi que le texte exact du message.

Le paquet de diagnostic contient des indicatifs et des adresses et n’a pas sa place dans un signalement public. Mentionnez seulement que
vous l’avez.
