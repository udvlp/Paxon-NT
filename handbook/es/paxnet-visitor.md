Esta página describe PaxNet desde el punto de vista de un usuario. Los comandos siguen el modelo de FlexNet.

## Conexión y prompt {#prompt}

Conéctate al nodo como a cualquier estación. Se presenta con la versión, el saludo y el prompt `=>`.

![Un usuario en el prompt de PaxNet, camino de DB0DEF](scene:paxnet-prompt)

Los comandos se pueden abreviar; no se distinguen mayúsculas y minúsculas. En caso de ambigüedad vale: `C` = `CONNECT`, `D` =
`DESTINATIONS`, `M` = `MAILBOX`, `MY` = `MYCALL`, `MH` = `MHEARD`, `S` = `STAT`. Una línea vacía vuelve a mostrar el prompt.

::: since 4.0.4070
El prompt, el [convers](page:convers) y la [BBS](page:paxnet-mailbox) responden de la misma forma:

- Los mensajes empiezan por `*** `, en minúsculas y sin punto. Un error de sintaxis da la sintaxis,
  `*** usage: CONVERS [channel]`, una palabra desconocida remite a la ayuda: `*** unknown command XYZ, H for help`.
- Antes de cada prompt hay una línea vacía, y las respuestas de varias líneas van entre líneas vacías.
- Lo que llega sin haberlo pedido (`TALK`, correo nuevo, una respuesta tardía de `FIND`) va aparte entre líneas vacías; después vuelve el
  prompt.
- Las fechas se escriben `24.12.26 14:05`, las duraciones `5m`, `4h05m` o `3d04h`.
- `HELP` escribe en mayúsculas las letras de cada comando que bastan: `MHeard`, `SETSearch`.
- Una línea vacía interrumpe una salida que aún está en curso.

Las palabras de las otras partes valen aquí también, escritas enteras: `BYE` y `EXIT` como `QUIT`, `MSG` como `TALK`, `WHO` como `USERS`.
Una `/` delante de un comando no estorba: `/quit`, `/help`, `/who`.
:::

## Conectar con otros destinos {#connect}

| Entrada | Efecto |
|---|---|
| `C DB0DEF` | conexión con DB0DEF, PaxNet elige la ruta |
| `C DB0DEF-5` | con SSID |
| `C 2:DL2ABC` | directamente en el puerto 2 |
| `C 2:DL2ABC DB0DIG` | en el puerto 2 a través del digipeater DB0DIG |
| `C GIESS` | nodo NET/ROM por su alias |
| `C -8` | el mismo indicativo que el nodo, SSID 8 |

::: since 4.0.4060
El operador puede crear [comandos propios](page:paxnet-setup#commands) que conectan con una estación determinada, por ejemplo `DX` con el
DX-Cluster. `HELP` los enumera.
:::

Si no se indica el puerto, PaxNet busca la ruta en este orden: destinos de FlexNet, nodos de NET/ROM y, por último, estaciones escuchadas.

Durante `link setup...`, cualquier entrada interrumpe el establecimiento. Si el destino desconecta, vuelves al prompt:

```
=>c db0net
link setup...
*** connected to DB0NET
...
*** reconnected to DB0XYZ

=>
```

| Mensaje | Causa |
|---|---|
| `*** failure with` | el destino no responde |
| `*** busy from` | el destino rechaza la conexión |
| `*** can't route` | no se conoce ninguna ruta |
| `*** no such port` | número de puerto desconocido, véase `PARMS` |
| `*** loop detected` | el destino es el propio nodo o tu propio indicativo, o la ruta vuelve atrás |
| `*** too many digis` | más de seis digipeaters; el nodo ocupa dos de los ocho campos |
| `Link failure with` | se ha perdido la conexión con el destino |

## Destinos y rutas {#destinations}

| Comando | Salida |
|---|---|
| `DEST` | todos los destinos de FlexNet con rango de SSID y tiempo en 1/10 s |
| `DEST DB0*` | selección, con `*` y `?` como comodines |
| `DEST < DB0ABC` | destinos a través del vecino DB0ABC |
| `DEST DB0DEF` | tiempo y ruta a DB0DEF |
| `DEST DB0DEF *` | tiempo a través de cada vecino |
| `DEST > DB0DEF` | ruta con los tiempos de cada tramo |
| `NODES` | nodos de NET/ROM; con `*`, en detalle |
| `NODES DB0NET` | ruta a un nodo y vuelta |
| `LINKS` | vecinos con protocolo, número de destinos, coste, tiempo y estado |

```
=>dest db0def
*** DB0DEF (0-3) T=2
*** route: DB0XYZ DB0ABC DB0DEF
```

La ruta llega poco después de la primera línea, porque la completan los nodos del camino.

## Encontrar estaciones {#stations}

| Comando | Salida |
|---|---|
| `MHEARD` | últimas estaciones escuchadas, 25 como máximo |
| `MHEARD 1 DL*` | solo el puerto 1, solo los indicativos que coinciden |
| `USERS` | conexiones a través del nodo |
| `FIND DL2ABC` | busca una estación |

`FIND` mira primero entre las conexiones del nodo, en el convers y entre los destinos: `*** DL2ABC is connected on port 19`. Si la estación no
está ahí, el nodo la llama por sus caminos de búsqueda durante 35 segundos como máximo. La respuesta indica el puerto y el
digipeater en el que está la estación, `*** DL2ABC found on port 1 via DB0ABC`, o cuándo se escuchó por última vez. Una línea vacía termina la
búsqueda.

::: since 4.0.4061
El convers muestra las estaciones sin SSID. Con SSID, `FIND DL2ABC-7`, el nodo sigue por eso buscando y solo menciona el convers si no
encuentra la estación: `*** DL2ABC-7 not found, DL2ABC is in the convers at db0abc`.
:::

::: since 4.0.4060
| Comando | Salida |
|---|---|
| `SETSEARCH` | caminos de búsqueda de `FIND`; el sysop los cambia con `WRITE S` |
:::

::: since 4.0.4064
| Comando | Salida |
|---|---|
| `FIND DL2ABC DB0ABC` | busca la estación solo en DB0ABC; el nodo encuentra el camino como con `CONNECT` |
:::

## Otros comandos {#others}

| Comando | Salida |
|---|---|
| `CONVERS 7` | pasa al [convers](page:convers), aquí al canal 7 |
| `INFO`, `AKTUELL` | textos del operador |
| `PARMS` | puertos con nombre, tipo, conexiones, tramas y cantidad de datos |
| `STAT` | tiempo en marcha y contadores del nodo |
| `BEACONS` | balizas del nodo |
| `MYCALL` | indicativos del nodo |
| `VERSION` | versión, sistema y copyright |
| `SYSOP` | inicio de sesión del [sysop](page:paxnet-sysop) |
| `HELP` | lista de comandos o texto del operador |
| `QUIT` | desconexión |

::: since 4.0.4063
| Comando | Salida |
|---|---|
| `HELP FIND` | detalles de un comando, en inglés; también abreviado (`H F`) y para los comandos propios del operador |

El nodo solo explica los comandos del sysop tras iniciar sesión.
:::

::: since 4.0.4065
| Comando | Salida |
|---|---|
| `LINKS *` | cuánto tiempo lleva establecido cada enlace y sus últimos 16 tiempos de ida y vuelta en 1/10 s, el más reciente primero |
| `PARMS` | muestra `down` en lugar del número de conexiones si el puerto ha fallado |
| `PARMS *` | tramas I por puerto: enviadas y repetidas, proporción sin repetición, recibidas y recibidas de nuevo, enlaces caídos |
| `TALK DL2ABC Hola` | envía una línea a DL2ABC; sin SSID, a todos los SSID |

`TALK` llega a las estaciones en el prompt y en el convers. Una estación conectada más allá no recibe nada, para que la línea no altere sus
datos.
:::

::: since 4.0.4069
| Comando | Salida |
|---|---|
| `MAILBOX` | lleva a la [BBS](page:paxnet-mailbox) del nodo, igual que `BBS` |

Si está desactivada, el nodo responde `*** unknown command`.
:::

::: since 4.0.4070
| Comando | Efecto |
|---|---|
| `WIDTH 40` | columnas de tu pantalla; por debajo de 80 el nodo parte sus respuestas en los espacios, con `0` nunca |
| `CHARSET utf8` | juego de caracteres de tu pantalla: `iso`, `ibm`, `utf8` o `ascii`; en él llegan las líneas de `TALK` |

Sin valor, ambos muestran lo que vale, `SET` muestra los dos. Valen también en el [convers](page:convers#display) y para las listas de la
[BBS](page:paxnet-mailbox#others); el nodo los recuerda para cada indicativo.

`TALK` llega como `*** talk from DL2ABC: Hola`. El nodo se despide con `73 de DB0XYZ`.
:::

::: since 4.0.4074
| Comando | Efecto |
|---|---|
| `LOGIN` | inicio de sesión con contraseña en un puerto que lo exige, por ejemplo en el [acceso de usuarios AXUDP](page:paxnet-ports#login) |

Hasta entonces el nodo responde allí con `*** LOGIN first` a `CONNECT`, `CONVERS`, `MAILBOX`, `TALK`, `FIND`, `WIDTH`, `CHARSET`, `SYSOP` y los
comandos propios del operador. La contraseña te la da el sysop. La consulta es la de [`SYSOP`](page:paxnet-sysop#login); Paxon la responde
solo si para el nodo hay una contraseña del tipo **Usuario** con el método `BayCom`, véase [Contraseñas](page:passwords).
:::

Sin tráfico, el nodo desconecta tras el tiempo ajustado, por defecto nunca, con `*** timeout`.
