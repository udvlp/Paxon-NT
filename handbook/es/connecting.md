Varias conexiones, rutas por digipeater, elección del canal de radio y del SSID, y qué ocurre al salir.

## Canales {#channels}

Cada conexión ocupa un *canal* de la barra que hay debajo del área de entrada. `F1` a `F10` eligen los canales 1 a 10; con `Mayús`, 11 a
20; con `Ctrl`, 21 a 30.

Una hoja amarilla indica texto por leer. El texto de un canal se conserva después de desconectar.

Por defecto hay ocho canales y pueden ser hasta 40: **Herramientas › Configuración › General**, campo **Canales**. **Líneas** fija
cuánto texto se guarda por canal.

## Estación y ruta {#path}

En el diálogo **Conectar**, el campo **Estación** lleva primero el destino y detrás la ruta de digipeaters:

| Entrada | Significado |
|---|---|
| `DB0XYZ` | directo |
| `DB0ABC DB0XYZ` | `DB0ABC` a través de `DB0XYZ` |
| `DL2ABC-7 DB0XYZ DB0ABC` | a través de `DB0XYZ` y luego `DB0ABC` |

Los digipeaters van en el orden en que la trama pasa por ellos. Se admiten hasta ocho; en medio puede figurar `via`.

![Una ruta a través de un digipeater y otra por la red de digipeaters](drawing:path)

En el digipeating por ruta, la confirmación va de extremo a extremo: si una trama se pierde en un tramo, el remitente la repite por toda
la ruta. Los digipeaters con funciones de red (FlexNet, NET/ROM, (X)NET, BPQ) aseguran cada tramo por separado. En ese caso, conecta con
el digipeater más cercano y sigue con `c DB0ABC`.

La lista del campo contiene las últimas estaciones llamadas con su canal de radio.

## Canal de radio {#ports}

En **Canales**, el diálogo muestra todos los [dispositivos](page:devices) listos. En este manual se llaman *canales de radio*, para
distinguirlos de los canales de la barra. Con el teclado se eligen con `F1` a `F12`.

![El diálogo «Conectar»](scene:connect)

## Indicativo propio y SSID {#my-call}

**Indicativo propio** contiene todos los indicativos con los SSID habilitados. Las conexiones con la misma estación remota en el mismo
canal de radio solo se distinguen por el indicativo propio; por eso Paxon propone un SSID libre.

## Desconexión {#disconnect}

**Conexión › Desconectar** transmite `DISC` y espera la confirmación (**Desconectando...**). Pulsar **Desconectar** otra vez libera el
canal de inmediato.

Si la estación remota ya no responde, Paxon indica «Fallo de enlace» al agotarse los intentos y libera el canal. El número de intentos y
el tiempo mínimo están entre los [parámetros AX.25](page:ax25#page).

## Salir con conexiones abiertas {#quit}

**Seguir en segundo plano**
:   La ventana se cierra y las conexiones se mantienen. Al volver a abrirla, las consolas contienen también el texto recibido
    entretanto.

**Salir**
:   El programa termina y guarda el estado de las conexiones. En el siguiente inicio las continúa, siempre que la estación remota no las
    haya dado por perdidas.

## Línea de comandos {#keys}

`Esc` abre una línea de comandos: `c DB0XYZ` establece una conexión y `d` la corta. Todas las teclas están en
[Teclas, archivos, línea de comandos](page:reference).
