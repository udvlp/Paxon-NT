Esta página trata la supervisión, las balizas, los bloqueos y los reinicios del nodo.

## Estado de PaxNet {#status}

**Ver › Estado de PaxNet** muestra el nodo en marcha, también el de otro ordenador.

![Los vecinos en la ventana Estado de PaxNet](scene:paxnet-status)

| Página | Contenido | Acción |
|---|---|---|
| **Vecinos** | estado, tiempo en ambos sentidos, coste, número de destinos | **Restablecer** reinicia el enlace |
| **Destinos** | todos los nodos y estaciones accesibles, con coste y vecino | **Buscar** filtra por indicativo o alias |
| **Conexiones** | usuarios en el prompt y conexiones que pasan por el nodo | **Desconectar** termina una conexión |

Los costes de FlexNet e INP3 son tiempos en 1/10 s: cuanto más bajos, mejor. En NET/ROM figura la calidad con `Q`: cuanto más alta, mejor.

::: since 4.0.4069
Con la [BBS](page:paxnet-mailbox) activada, la línea sobre las páginas indica el número de mensajes, el de los no leídos y el tamaño.
:::

## Balizas {#beacons}

Las balizas del nodo están en **Conexión › Baliza**: elige como indicativo el de PaxNet. No se emiten mientras PaxNet está desactivado. El
texto, el intervalo y las variables se describen en [Baliza y APRS](page:beacon-aprs).

Por radio las edita el sysop con `WRITE B`, en cada línea `minutos puerto destino [digipeaters] :texto`:

```
30 1 QST :PaxNet DB0XYZ, JO40AA
```

`*` en lugar del número de puerto transmite en todos los canales del nodo. `BEACONS` muestra la lista a cualquier usuario.

## Lista de bloqueo {#blocked}

La página **Bloqueo** de **Herramientas › PaxNet** contiene en cada línea `[puerto:]patrón [conexiones]`:

| Línea | Efecto |
|---|---|
| `DL1ABC` | bloqueado, todos los SSID, todos los puertos |
| `1:DL1ABC` | bloqueado en el puerto 1 |
| `2:DL* 3` | como máximo tres conexiones por estación en el puerto 2 |
| `N0CALL*` | todos los indicativos que empiezan así |

El indicativo va sin SSID. Vale la primera línea que coincide. Los vecinos introducidos no se ven afectados.

## Reinicio {#restart}

Al terminar, PaxNet guarda los vecinos, los usuarios y las conexiones que pasan por él y los continúa tras el inicio, siempre que hayan pasado
15 minutos como máximo. Las estaciones solo notan una pausa. Esto vale también para las actualizaciones.

Los enlaces de convers por TCP se establecen de nuevo; los demás, solo si tras una actualización cambia la versión que PaxNet anuncia en el
convers (`pax-4.0`, sin el último número). Solo así conocen los socios la nueva. Tras un fallo del programa o un corte de corriente se
pierden todas las conexiones.

## Registro {#log}

`paxon-core.log`, en la carpeta de datos, contiene los cambios de estado de los puertos y vecinos y los inicios de sesión y cambios del
sysop. En Linux con systemd figura además en el journal.

## Copia de seguridad {#backup}

Los ajustes de PaxNet forman parte de la [copia de seguridad](page:backup). La contraseña de sysop solo está incluida si se incluyen las
contraseñas.

## Solución de problemas {#trouble}

El nodo no sigue funcionando tras cerrar la sesión
:   Paxon termina con la sesión. Para el uso permanente hace falta el [servicio](page:without-window#system-service).

**Estado de PaxNet** falta en el menú
:   PaxNet está desactivado.

Un usuario bloquea el canal
:   Desconéctalo en **Conexiones** y limítalo en la lista de bloqueo.
