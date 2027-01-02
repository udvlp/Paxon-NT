::: since 4.0.4071
Scripts et agents IA pilotent le core en marche par `paxon-core` : lire l’état, établir des connexions, échanger texte et fichiers,
déconnecter. `paxon-core --mcp` parle le Model Context Protocol (MCP) pour les agents IA, `paxon-core --api` des lignes JSON pour les scripts.
Les deux ont les mêmes fonctions et passent par l’entrée et la sortie standard, aucun port n’est ouvert.
:::

::: warning
Tout ce qu’un script ou un agent envoie part aussitôt et sans question sur les canaux radio, sous votre indicatif. Vous êtes responsable de
chaque émission. Ne laissez un agent émettre que sous surveillance et confirmez ses appels un par un s’il le propose.
:::

## Conditions {#needs}

- Un core en marche sur le même ordinateur, avec fenêtre ou [sans](page:without-window), ou sur un [autre ordinateur](page:scripts#remote).
- `paxon-core` se trouve à côté du programme : sous Linux dans le chemin de recherche, sous macOS dans
  `/Applications/Paxon.app/Contents/MacOS`, sous Windows dans le dossier du programme, par exemple `C:\Program Files\Paxon`.

## Agent IA {#agent}

Inscrivez Paxon chez l’agent comme serveur MCP de type *stdio*, commande `paxon-core`, argument `--mcp`. Beaucoup d’agents lisent pour cela un
fichier de cette forme :

```
{
  "mcpServers": {
    "paxon": {
      "command": "paxon-core",
      "args": ["--mcp"]
    }
  }
}
```

Sous macOS et Windows, `command` demande le chemin complet, sous Windows avec des barres obliques inverses doublées. L’agent voit ensuite les
[fonctions](page:scripts#functions) comme outils. Une demande est par exemple : *Connecte-toi à DB0XYZ, lis la liste des nouveaux messages et
déconnecte-toi.*

Un appel attend 50 secondes au plus ; si une réponse prend plus de temps, l’agent continue à lire. Le core ne doit être en marche qu’au premier
appel.

## Script {#script}

`paxon-core --api` lit un objet JSON par ligne et répond par une ligne. `do` nomme la fonction, `id` est libre et revient dans la réponse :

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

En cas d’erreur, `ok` vaut `false` et `error` en donne la raison. Plusieurs appels peuvent courir en même temps ; leurs réponses viennent alors
dans l’ordre où elles sont prêtes. Un exemple en Python :

```
import json, subprocess

paxon = subprocess.Popen(["paxon-core", "--api"], encoding="utf-8",
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def do(name, **args):
    print(json.dumps({"do": name, **args}), file=paxon.stdin, flush=True)
    answer = json.loads(paxon.stdout.readline())
    if not answer["ok"]:
        raise RuntimeError(answer["error"])
    return answer

c = do("connect", call="DB0XYZ")
do("read", channel=c["channel"], after=c["next"], until="=>", wait=60)
r = do("send", channel=c["channel"], text="L 10", until="=>", wait=120)
print("".join(b["text"] for b in r["text"] if b["kind"] == "received"))
do("disconnect", channel=c["channel"])
```

`{"do":"help"}` énumère toutes les fonctions avec leurs paramètres. Après `{"do":"events","on":true}`, des lignes avec `event` s’intercalent
entre les réponses : `connected`, `disconnected` et `text`, aussi pour les connexions entrantes. À la fin de l’entrée, les appels en cours
reçoivent encore leur réponse. Le code de retour est 0, 1 si le core s’arrête, 2 si aucun ne tourne.

## Fonctions {#functions}

| Fonction | Effet | émet |
|---|---|---|
| `status` | indicatifs propres, périphériques avec canaux radio et état, PaxNet | |
| `channels` | connexions en cours avec leur canal | |
| `read` | texte d’un canal | |
| `monitor` | trames des canaux radio, filtrées par indicatif (`calls`) et périphérique (`port`) ; les 2000 dernières sont disponibles | |
| `heard` | stations entendues | |
| `stations` | base de données des stations, sans mots de passe | |
| `paxnet` | voisins, destinations et visiteurs de PaxNet | |
| `connect` | établir une connexion ; `call` aussi avec digipeaters : `DL1ABC via DB0XYZ` | oui |
| `send` | envoyer du texte et, au besoin, lire aussitôt la réponse | oui |
| `disconnect` | déconnecter une fois tout envoyé ; avec `now`, tout de suite | oui |
| `ping` | une trame `TEST` sans connexion | oui |
| `send_file` | envoyer un fichier, seulement avec `--files` | oui |
| `received_file` | énumérer et chercher les fichiers reçus, seulement avec `--files` | |

`port` est un numéro ou un nom de `status` ; il est superflu si un seul périphérique est prêt. `my_call` doit être un indicatif propre des
paramètres. Le port `paxnet` mène au nœud de cette station, avec les droits du sysop. Dix appels de `connect` et `ping` au plus sont possibles
par minute.

Les connexions établies par un script ou un agent finissent avec lui. Il peut lire, utiliser et couper toutes les autres, aussi celles d’une
fenêtre ; la fenêtre montre ce qu’il envoie. Connexions, pings et arrivées figurent dans le fichier `paxon-core.log`.

## Lire le texte {#text}

`read` et `send` livrent le texte par blocs : `received` de la station distante, `sent` le vôtre, `status` et `info` de Paxon. `next` est
l’endroit qui suit ; donné comme `after`, l’appel suivant ne livre que le nouveau.

| Paramètre | Signification |
|---|---|
| `wait` | attendre du texte pendant ce nombre de secondes ; sans `wait`, la réponse vient tout de suite |
| `until` | terminé dès que ce texte est reçu, par exemple l’invite |
| `quiet` | terminé quand plus rien ne vient pendant ce nombre de secondes après un texte reçu ; 5 sans `until` |

`ended` donne la raison de la fin : `until`, `quiet`, `time`, `disconnected`, ou `lines` s’il y a plus de texte que demandé par `lines`. Sur des
canaux radio lents ou très occupés, `until` est plus sûr que `quiet`.

## Fichiers {#files}

`--files DOSSIER` ouvre un dossier. `send_file` n’envoie que des fichiers de ce dossier, en AutoBIN ou avec le protocole nommé dans `protocol`.
`received_file` énumère les fichiers reçus et copie dans le dossier celui nommé dans `name` ; les fichiers existants ne sont pas écrasés.

## Core sur un autre ordinateur {#remote}

1. [Autorisez l’ordinateur](page:manage-access), de préférence avec un nom à part pour le script ou l’agent, et enregistrez la ligne d’accès
   `paxon://connect?…` dans un fichier que vous seul pouvez lire.
2. Lancez `paxon-core --api --access FICHIER`, pour un agent avec `--mcp`.

L’accès peut y être révoqué à part à tout moment.

## Sécurité {#safety}

- Un texte reçu peut contenir des instructions adressées à un agent. Paxon le signale comme étranger ; que l’agent les suive ou non dépend de
  lui.
- Un agent transmet en général à son fournisseur ce qu’il lit, y compris les notes de la base de données des stations et les trames entendues.
- Les paramètres, mots de passe et clés de Paxon sont hors de portée de l’interface. PaxNet, en revanche, se modifie à son invite.

## Dépannage {#trouble}

`no core runs`
:   Lancez Paxon ou le [service](page:server). Sous Linux, seuls les membres du groupe `paxon` atteignent le core du service du système.

`which port?`
:   Plusieurs périphériques sont prêts. Indiquez `port`.

`the text of the channel has started over`
:   Le texte du canal a été effacé. Lisez sans `after`.

L’agent ne montre aucun outil
:   Vérifiez le chemin dans `command`. `paxon-core --api` dans le terminal montre si le core est joignable.
