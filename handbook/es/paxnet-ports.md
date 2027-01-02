La página **Canales** de **Herramientas › PaxNet** fija dónde trabaja el nodo y qué se permite en cada canal.

![Los canales de PaxNet con números de puerto y propiedades](scene:paxnet-channels)

## Números de puerto {#numbers}

Los usuarios, el sysop y las líneas de los ajustes designan un canal por su número, de 0 a 99. Por defecto es la posición en la lista de
dispositivos, contada desde 0. Si cambias un **Número de puerto** en el diálogo, Paxon adapta las líneas de vecinos, caminos de búsqueda y
lista de bloqueo.

Lo habitual son números bajos para los canales de usuarios. Aparecen en `PARMS` y conviene incluirlos en el texto de `INFO`. El
[monitor](page:monitor#line) muestra el mismo número.

::: since 4.0.4067
Un número detrás del nodo en el camino de una trama UI también designa el canal: con el camino `DB0XYZ 2` sale por el puerto 2. PaxNet quita
el número del camino.
:::

## Propiedades {#properties}

La casilla de la lista activa PaxNet en el canal. Para el canal seleccionado vale:

| Ajuste | Efecto |
|---|---|
| **Los usuarios pueden conectar** | sin marcar: solo los vecinos y lo que llega a través de ellos; para enlaces |
| **Reservado a PaxNet, no a Paxon** | el terminal no acepta allí conexiones ni ofrece el canal al conectar |
| **Encontrar por sí mismo vecinos FlexNet** | véase [FlexNet](page:paxnet-neighbours#flexnet) |
| **NET/ROM: enviar y aceptar NODES** | véase [NET/ROM](page:paxnet-neighbours#netrom) |
| **Maestro DAMA** | PaxNet interroga a los usuarios del canal |

Sin **Reservado a PaxNet, no a Paxon**, el terminal y el nodo comparten el canal; los indicativos deciden quién recibe una conexión.

## TNC en modo host y PC/FlexNet {#access}

::: since 4.0.4066
En los canales de estos dispositivos PaxNet ofrece solo acceso: las estaciones conectan allí con el nodo y desde el prompt se alcanzan las
estaciones del canal. Los canales aparecen en la lista en cuanto funciona el dispositivo, están desactivados y llevan la propiedad
**solo acceso**.

| | En estos canales |
|---|---|
| posible | conexiones al prompt, a destinos y vecinos en otros canales, a estaciones del canal, estaciones escuchadas, balizas |
| no posible | vecinos, digipeating, `FIND`, `PING`, maestro DAMA |

- Cada indicativo de PaxNet ocupa un canal del TNC en modo host, después de los de Paxon. No configures más SSID que canales libres tenga
  el TNC.
- Hacia fuera PaxNet llama con el indicativo del usuario y el SSID invertido: `DL1ABC-1` pasa a ser `DL1ABC-14`.
- Las conexiones por estos canales terminan al reiniciar el core.
- `PC/FlexNet` y PaxNet necesitan indicativos distintos.
- Si el TNC admite [6PACK](page:sixpack) o [KISS](page:kiss), configúralo mejor así: entonces no rigen estos límites.

La función aún no se ha probado con un TNC ni con `PC/FlexNet`.
:::

## Acceso por Internet {#internet}

Los usuarios de cualquier dirección llegan a PaxNet por el dispositivo [AXUDP acceso de usuarios](page:axudp-users) sin estar introducidos
allí. Los indicativos no se comprueban en este canal. No lo uses por eso para enlaces: los vecinos tienen su propio dispositivo
[AXUDP](page:axudp).

## Inicio de sesión en el acceso de usuarios AXUDP {#login}

::: since 4.0.4074
En las propiedades del dispositivo [AXUDP acceso de usuarios](page:axudp-users), página **Inicio de sesión**, puedes exigir que las
estaciones inicien sesión primero en [PaxNet](page:paxnet-overview). Hasta entonces el acceso solo acepta de una estación conexiones con el
propio PaxNet, y allí solo tiene el prompt: sin conexiones más allá, sin digipeating, sin convers, sin BBS.

1. Pon el puerto en servicio en PaxNet, véase [Propiedades](page:paxnet-ports#properties).
2. Activa **Las estaciones inician sesión en PaxNet con LOGIN**.
3. En **Admitidos** introduce en cada línea un indicativo sin SSID y detrás su contraseña, de al menos 20 caracteres. Vale para todos los SSID.
4. Da a cada usuario su contraseña por una vía confidencial, no por radio ni por el acceso.

El usuario se conecta a PaxNet, introduce [`LOGIN`](page:paxnet-visitor#others) y responde a la consulta de cinco posiciones de su contraseña.

- La sesión vale para todos los SSID del indicativo en esa dirección, también tras la desconexión y para otras conexiones. Termina con otra
  dirección, tras una hora sin señales de vida y cuando quitas el indicativo. Un keepalive la mantiene.
- Tras tres respuestas falsas el indicativo queda bloqueado 60 minutos.
- A las estaciones sin sesión el acceso solo les envía lo que es para ellas, ninguna baliza.
- También el sysop inicia sesión aquí primero con `LOGIN` y luego con `SYSOP`.
- Los nodos vecinos no pueden iniciar sesión. Necesitan un dispositivo [AXUDP](page:axudp) con dirección fija.

AXUDP sigue sin cifrar: cada inicio de sesión revela cinco caracteres de la contraseña, y quien falsifique la dirección de un usuario con
sesión puede transmitir en su nombre. Usa contraseñas largas y aleatorias y cámbialas de vez en cuando.
:::

## DAMA {#dama}

Como maestro DAMA, PaxNet interroga por turnos a las estaciones conectadas, que solo transmiten cuando se les pide. Así se evitan colisiones
en canales donde los usuarios no se escuchan entre sí.

- Las estaciones con datos se interrogan más a menudo; las inactivas, solo cada 10 segundos.
- Cada 30 segundos, el maestro deja una pausa para nuevas conexiones.
- En un canal solo puede trabajar un maestro. En los enlaces, DAMA queda desactivado.

El usuario no necesita activar DAMA en Paxon; su terminal reconoce al maestro por sus tramas.

::: more
La función está probada con (X)NET como esclavo, todavía no con un TNC en un canal de radio.
:::

## Varios canales en un mismo transmisor {#shared}

Los canales que comparten un transmisor o una antena no deben transmitir a la vez. En **Canales en un transmisor, por línea** va una línea
por transmisor con los números de puerto y la velocidad en radio:

```
1 2 9600
```

Los canales transmiten entonces por turnos. Paxon calcula el tiempo de transmisión a partir de la longitud y la velocidad; si no se indica,
valen 1200 bit/s. Los soundmodems de un mismo equipo ya se coordinan por sí mismos.

## Parámetros de transmisión {#tx}

TXDELAY, persistencia y slottime pertenecen al dispositivo y están en **Herramientas › Configuración › Dispositivos**. El sysop también puede
cambiar el TXDELAY [por radio](page:paxnet-sysop#commands).
