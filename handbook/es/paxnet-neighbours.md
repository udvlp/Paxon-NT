Un vecino es otro nodo con el que PaxNet mantiene una conexión permanente e intercambia destinos. Ambos operadores introducen el enlace.

![Cuatro nodos con FlexNet y NET/ROM, y lo que DB0XYZ conoce de ellos](drawing:paxnet-net)

## Introducir vecinos {#add}

1. Configura el enlace como dispositivo, por ejemplo [AXUDP](page:axudp).
2. Mira en **Herramientas › PaxNet**, página **Canales**, el número de puerto del canal.
3. Introduce en la página **Vecinos** una línea por vecino.
4. En los enlaces puros, quita la marca de **Los usuarios pueden conectar**. El vecino y todo lo que llega a través de él siguen
   permitidos.

![Tres vecinos: FlexNet, NET/ROM y una BBS](scene:paxnet-neighbours)

Formato de una línea: `puerto indicativo [digipeaters] [tipo] [número] [carácter]`

| Línea | Vecino |
|---|---|
| `2 DB0ABC` | FlexNet en el puerto 2 |
| `1 DB0ABC DB0DIG` | FlexNet en el puerto 1 a través del digipeater DB0DIG |
| `3 DB0NET NETROM 192` | NET/ROM con calidad 192 |
| `3 DB0NET INP3` | NET/ROM con INP3 |
| `1 DB0MBX-8 LOCAL` | estación sin protocolo de red, véase [BBS en el nodo](page:paxnet-local) |

## FlexNet {#flexnet}

Los costes son tiempos en 1/10 s. PaxNet mide cada enlace continuamente y elige la ruta con la suma más baja. Un carácter al final de la
línea limita lo que se anuncia:

| Carácter | Efecto |
|---|---|
| `-` | no se anuncia el propio vecino |
| `!` | no se anuncian los destinos del vecino |
| `>` | ambas cosas |
| `)` | ambas cosas, y los usuarios no ven el vecino |
| `+` | coste aumentado en 2000, solo como ruta de reserva |
| `=` | no se anuncian los destinos del vecino, y él no recibe destinos |
| `<` | el vecino no recibe destinos |

::: since 4.0.4070
Si una ruta falla o empeora, PaxNet toma enseguida otra cuando su coste muestra que no vuelve a pasar por el propio PaxNet. Si no, retira el
destino y espera a que los vecinos lo sepan: 30 s y dos tiempos del enlace más lento, como máximo 5 minutos mientras los costes anunciados
sigan subiendo. Durante ese tiempo, el destino falta en la lista.

Un enlace que falla más de tres veces en una hora cuesta 20 más por cada fallo adicional, hasta que haya pasado una hora desde ese fallo. Si
PaxNet tiene que repetir tramas, el coste sube con su proporción: si una de cada dos tramas sale dos veces, el tiempo propio cuenta una vez
y media, como máximo cuatro veces. Si un enlace se vuelve de repente más lento, su coste sube tras tres mediciones.

Si una petición de conexión vuelve a PaxNet por otros nodos o el enlace falla durante el establecimiento, PaxNet lo intenta una vez por otra
ruta. Si no hay ninguna, quien llama recibe enseguida un rechazo. Si la estación llamada no responde o rechaza la conexión, no hay más
intentos.
:::

Con **Encontrar por sí mismo vecinos FlexNet**, en la página **Canales**, los nodos de un canal común se llaman con tramas UI a `FLXNET` y
establecen el enlace sin necesidad de introducirlo. Es adecuado para canales en los que solo trabajan nodos conocidos.

::: since 4.0.4071
Una estación encontrada así no cuenta como nodo hasta que ha enviado el init de FlexNet por el enlace. Hasta entonces solo tiene los derechos
de un usuario: si se conecta con PaxNet y envía texto, o nada durante 30 segundos, recibe el prompt.
:::

## NET/ROM {#netrom}

1. Pon en la página **Red** un **Alias** de seis caracteres como máximo. Sin alias, NET/ROM está desactivado.
2. Introduce el vecino con `NETROM` y la calidad, o con `INP3`.
3. Marca para el canal **NET/ROM: enviar y aceptar NODES** si allí debe haber difusiones. Con INP3, los vecinos intercambian sus destinos
   por el enlace.

PaxNet llega a los vecinos NET/ROM y a los nodos que hay detrás por circuitos; a los destinos de FlexNet, por la capa 2.

## El otro lado {#other-side}

En los ejemplos, PaxNet es DB0XYZ en `paxnet.example.org`; ambos lados usan el puerto UDP 10093.

### (X)NET {#xnet}

En `AUTOEXEC.NET`, puerto 1:

```
att ip0 axudp 1 1 l10093 d10093 <IP of DB0XYZ>
router flexnet add 1 DB0XYZ
```

Para NET/ROM e INP3, en lugar de la segunda línea:

```
po 1 acon 1
po 1 quality 200
router bc add 1 DB0XYZ
```

(X)NET responde siempre a la dirección y al puerto introducidos. Por eso, detrás de NAT hace falta redirigir el puerto en el lado de PaxNet.

### LinBPQ {#linbpq}

En `bpq32.cfg`, para NET/ROM:

```
PORT
 PORTNUM=2
 ID=AXUDP
 DRIVER=BPQAXIP
 QUALITY=200
 CONFIG
 UDP 10093
 BROADCAST NODES
 MAP DB0XYZ paxnet.example.org UDP 10093 B
ENDPORT

ROUTES:
DB0XYZ,200,2
***
```

INP3 necesita `ENABLEINP3=1` en el puerto, la ruta `DB0XYZ,200,2,0,0,0,1` y, a nivel global, `PREFERINP3ROUTES=1`. LinBPQ descarta las tramas
de estaciones sin entrada `MAP`; las conexiones por NET/ROM no se ven afectadas.

### FlexNet32 {#flexnet32}

1. Añade en FlexNet un canal con el controlador AXIP. Introduce la dirección IPv4 y el puerto UDP de PaxNet y el puerto propio; por defecto
   es el 93.
2. Introduce DB0XYZ como enlace en este canal.

FlexNet32 comprueba la dirección y el puerto del remitente. Detrás de NAT, el router no debe cambiar el puerto.

### PaxNet {#paxnet}

Ambos lados introducen el dispositivo y la línea del vecino. Si falta la línea en un lado, el nodo aparece allí en el prompt como un usuario
corriente.

## Caminos de búsqueda para FIND {#find}

`FIND` llama en todos los canales en los que pueden conectar usuarios. Las entradas de **Caminos de búsqueda para FIND** sustituyen este
valor por defecto, por ejemplo `1` para el puerto 1 en directo y `1 DB0DIG` a través de un digipeater.

El camino de búsqueda `14 DB0ABC` pasa por un nodo vecino: este transmite la llamada y encuentra así estaciones en su acceso de usuarios. Con
FlexNet hay que añadir el SSID del puerto de usuarios, por ejemplo `14 DB0ABC-3`. Cada acceso es un camino de búsqueda propio; la
respuesta indica aquel en el que está la estación.

::: since 4.0.4064
El nodo del camino de búsqueda no tiene que ser vecino: PaxNet inserta él mismo los nodos intermedios, como con `CONNECT`, aunque el camino
pase por otro puerto. El puerto indicado vale si PaxNet escucha allí ese nodo directamente o no conoce ningún camino hacia él.
:::

El propio PaxNet transmite por todos los puertos de usuarios la llamada de búsqueda de otro nodo si no conoce la estación.

## Ajustes de red {#settings}

| Ajuste | Significado |
|---|---|
| **Alias** | nombre en NET/ROM; vacío: sin NET/ROM |
| **Enviar NODES cada** | intervalo de las difusiones en minutos, por defecto 60, 0 = nunca |
| **Horizonte** | se omiten los destinos de FlexNet con este tiempo o más, de 16 a 5000, por defecto 3000 |
| **Caminos de búsqueda para FIND** | puertos y digipeaters para `FIND` |

## Solución de problemas {#trouble}

El estado lo muestran `LINKS` en el prompt y **Ver › Estado de PaxNet**; las tramas, el [monitor](page:monitor).

Estado **conectando**
:   El vecino no responde. Comprueba el enlace, el número de puerto y el indicativo, incluido el SSID.

Estado **en espera**
:   La capa 2 está establecida, pero el protocolo de red no responde: en el otro lado falta la entrada o está configurado para el otro
    protocolo.

Estado **conectado**, pero sin destinos
:   Tras el establecimiento, el primer intercambio tarda en FlexNet hasta unos minutos. Si la lista sigue vacía, un carácter en la línea del
    otro lado retiene los destinos.

Coste 600 poco después del establecimiento
:   El tiempo aún no se ha medido. El valor baja con las siguientes mediciones. Tras un fallo del enlace, FlexNet muestra a sus usuarios
    costes más altos durante más tiempo, porque su media empieza en 600; PaxNet lo descuenta a partir de la versión 4.0.4070.

«Línea no entendida»
:   El orden de los datos no es correcto o falta el número de puerto.
