La página **Canales** de **Herramientas › PaxNet** fija dónde trabaja el nodo y qué se permite en cada canal.

![Los canales de PaxNet con números de puerto y propiedades](scene:paxnet-channels)

## Números de puerto {#numbers}

Los usuarios, el sysop y las líneas de los ajustes designan un canal por su número, de 0 a 99. Por defecto es la posición en la lista de
dispositivos, contada desde 0. Si cambias un **Número de puerto** en el diálogo, Paxon adapta las líneas de vecinos, caminos de búsqueda y
lista de bloqueo.

Lo habitual son números bajos para los canales de usuarios. Aparecen en `PARMS` y conviene incluirlos en el texto de `INFO`. El
[monitor](page:monitor#line) muestra el mismo número.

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

## Acceso por Internet {#internet}

Los usuarios de cualquier dirección llegan a PaxNet por el dispositivo [AXUDP acceso de usuarios](page:axudp-users) sin estar introducidos
allí. Los indicativos no se comprueban en este canal. No lo uses por eso para enlaces: los vecinos tienen su propio dispositivo
[AXUDP](page:axudp).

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
