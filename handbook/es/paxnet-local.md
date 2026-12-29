Una estación sin protocolo de red propio, por ejemplo una BBS, se introduce como vecino local. PaxNet la anuncia en la red y le pasa las
conexiones.

![Conexiones a DB0XYZ y a la BBS DB0XYZ-8](drawing:paxnet-mailbox)

## BBS con indicativo propio {#own-call}

La línea de la página **Vecinos** indica el puerto, el indicativo y `LOCAL`:

```
1 DB0MBX-8 LOCAL
```

Los usuarios llegan a la BBS desde el prompt con `C DB0MBX-8`. Los vecinos FlexNet la reciben como destino con coste 20. Si ocupa varios
SSID, el más alto va detrás: `1 DB0MBX-8 LOCAL 9` abarca 8 y 9.

## BBS con un SSID del nodo {#own-ssid}

Una BBS también puede recibir un SSID del rango de PaxNet:

```
1 DB0XYZ-8 LOCAL
```

- Las conexiones a DB0XYZ-8 llegan a la BBS desde toda la red; en el prompt basta `C -8`.
- Si deja cuatro SABM sin respuesta, calla durante 20 segundos o rechaza la conexión, PaxNet recibe en el prompt a quien llama. Por AXUDP esto
  tarda unos 4 segundos. Durante tres minutos, las siguientes llamadas van directamente allí, salvo que la BBS se vuelva a escuchar.
- Los vecinos no reciben un destino adicional, porque el SSID ya pertenece al nodo.
- PaxNet debe conservar al menos un SSID para sí mismo.

## Caracteres de FlexNet {#signs}

::: since 4.0.4062
En lugar de `LOCAL` bastan los caracteres de FlexNet al final de la línea; el SSID más alto va delante: `1 DB0MBX-8 9 $`. PaxNet no mide el
tiempo en ninguno de estos casos.

| Línea | Efecto |
|---|---|
| `1 DB0MBX-8 $` | como `1 DB0MBX-8 LOCAL` |
| `1 DB0ABC-9 #` | igual, pero solo el sysop ve la estación en `LINKS`, `DESTINATIONS` y `FIND` |

A una estación con `#`, por ejemplo un terminal de servicio, sigue llegando quien conozca su indicativo. Se anuncia a los vecinos; con
`1 DB0ABC-9 LOCAL )`, no.
:::

::: since 4.0.4063
Con `@`, PaxNet comprueba continuamente si la estación está ahí: `1 DB0MBX-8 @`. Le envía un SABM cada tres minutos y, tras un fallo, cada
minuto. Como respuesta basta UA o DM; tras UA, PaxNet desconecta enseguida con DISC. `LINKS` muestra el tiempo medido en 1/10 s, por ejemplo
`3/-`, que es también el coste del destino.

- Si la estación no responde, ya no espera nadie: con un SSID del nodo, quien llama recibe enseguida el prompt; con un indicativo propio de la
  estación, un rechazo. Los vecinos se enteran de que el destino falta.
- En cuanto PaxNet vuelve a escuchar la estación, repite la comprobación.
- La BBS puede bloquear el indicativo del nodo, siempre que rechace la conexión con DM.
:::

## Enlace con la BBS {#link}

| BBS | Enlace |
|---|---|
| en otro ordenador | AXUDP |
| en el mismo ordenador | AXUDP por `127.0.0.1` con dos puertos UDP distintos |
| detrás de un TNC | 6PACK o KISS en un puerto serie |

No quites en este enlace la marca de **Los usuarios pueden conectar** si la propia BBS establece conexiones a través de PaxNet, por ejemplo
para store and forward. Para el nodo es un usuario.

## Terminal del operador {#terminal}

A los indicativos propios de Paxon se llega por el canal «PaxNet»: un usuario conecta en el prompt con `C DL1ABC` y la conexión aparece en el
terminal. Para ello no hace falta ninguna entrada.

## Solución de problemas {#trouble}

En lugar de la BBS responde el prompt
:   La BBS no ha aceptado la conexión. Comprueba el enlace con una conexión desde el terminal y el número de puerto de la línea.

La BBS no puede conectar a través de PaxNet
:   En el canal falta **Los usuarios pueden conectar**, o **Conexiones por estación** es demasiado bajo.
