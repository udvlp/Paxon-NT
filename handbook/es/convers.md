El convers es una conferencia en canales. PaxNet contiene un servidor de convers propio con el protocolo de ppconvers, que se puede enlazar
con los de otros nodos.

## Entrar {#start}

En el prompt del nodo, `CONVERS 7` pasa al canal 7; sin número, al canal 0. Son válidos de 0 a 32767.

![El canal 7 del convers con participantes en dos nodos](scene:convers)

- El texto sin `/` llega a todos los del canal.
- `/personal Anna, Sample City` da a conocer el nombre y la ubicación; el servidor recuerda el texto de forma permanente.
- `/quit` termina el convers y devuelve al prompt.

Los comandos se pueden abreviar. El límite de inactividad del nodo no vale en el convers.

::: since 4.0.4070
Las líneas del servidor empiezan por `*** `, en minúsculas y sin punto, como en el [prompt](page:paxnet-visitor#prompt). Al entrar indica
el número de participantes y el canal; al salir escribe `*** 73 de db0xyz`.

- `/help who` muestra las líneas de la ayuda sobre un comando; la ayuda escribe en mayúsculas las letras que bastan.
- `/mail` lleva directamente a la [BBS](page:paxnet-mailbox) del nodo, si tiene una.
- Una línea que solo contiene `quit`, `bye`, `exit` o `help` no va al canal: el servidor indica el comando con `/`.
:::

::: since 4.0.4069
Otros nodos y servidores desconectan a quien no envía nada durante mucho tiempo. Por eso, en el convers Paxon envía una línea vacía 25
minutos después de tu última línea; nadie la ve, tampoco tú. En el chat de BPQ no lo hace.
:::

## Canales {#channels}

| Comando | Efecto |
|---|---|
| `/channel 9` | entra en el canal 9 o lo convierte en el actual; los demás se mantienen |
| `/leave 9` | sale del canal 9 |
| `/list` | canales con tema y participantes |
| `/topic Antennas` | fija el tema, `/topic @` lo borra |
| `/invite dl2abc` | invita al canal actual |

## Participantes {#users}

| Comando | Salida |
|---|---|
| `/who` | canales y participantes |
| `/who *` | participantes del canal actual, en detalle |
| `/who @db0abc` | participantes en un servidor |
| `/online` | todos los participantes, uno por línea |
| `/whois dl2abc` | datos de un participante |
| `/notify +dl2abc` | avisa cuando aparece la estación |
| `/filter +dl3abc` | oculta lo que escribe; con `-` se vuelve a mostrar |

## Mensajes {#messages}

| Comando | Efecto |
|---|---|
| `/msg dl2abc text` | mensaje privado |
| `/msg #9 text` | a otro canal en el que has entrado |
| `/query dl2abc` | todo lo siguiente va solo a esta estación; `/query` lo anula |
| `/all text` | a todos los canales en los que has entrado |
| `/me takes it down` | describe una acción |
| `/away dinner` | te da por ausente; `/away` lo anula |

Los mensajes privados solo son privados dentro del convers. Por radio los puede leer cualquiera.

## Modos de canal {#modes}

Quien abre un canal a partir del 1 es su operador. `/mode` muestra los modos, `/mode +pt` los pone, `/mode -p` los quita.

| Modo | Significado |
|---|---|
| `p` | acceso solo con invitación |
| `t` | solo los operadores fijan el tema |
| `m` | solo los operadores escriben |
| `s` | número oculto para los de fuera |
| `i` | canal invisible para los de fuera |
| `l` | solo en este servidor |

`/mode o dl2abc` nombra a otro operador.

## Presentación {#display}

| Comando | Efecto |
|---|---|
| `/width 0` | deja los saltos de línea al terminal; si no, el número de columnas |
| `/charset utf8` | juego de caracteres: `iso`, `ibm`, `utf8` o `ascii`; para Paxon sirve `iso` |
| `/verbose` | muestra o no quién entra y quién sale |

::: since 4.0.4070
`/width` y `/charset` valen para todo el nodo: en el [prompt](page:paxnet-visitor#others) y en la BBS son `WIDTH` y `CHARSET`.
:::

::: since 4.0.4066
Paxon muestra igual el convers de todos los nodos: el texto de un mensaje empieza siempre tras 10 caracteres, también en las líneas
siguientes y con indicativos cortos.
:::

::: since 4.0.4069
Paxon muestra tus propias líneas como el servidor muestra las de los demás: con dos puntos tras el indicativo o, en cuanto llega una línea
sin ellos, sin dos puntos.
:::

## Red y servidores {#net}

| Comando | Salida |
|---|---|
| `/hosts` | servidores de la red con tiempo y número de participantes |
| `/hosts db0def` | ruta a un servidor |
| `/links` | enlaces de este servidor |
| `/sysinfo db0abc` | datos del operador |
| `/time`, `/uptime`, `/version` | hora, tiempo en marcha y versión del servidor |
| `/beep` | señal acústica de prueba |
| `/help` | lista de comandos |

Qué números son habituales en una red lo deciden sus operadores.
