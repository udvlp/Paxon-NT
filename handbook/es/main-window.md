La ventana principal durante una conexión con `DB0XYZ`:

![La ventana principal durante una conexión con DB0XYZ](scene:main-connected#marks)

1. *Barra de menús*
2. *Ordenador y dispositivos*: el ordenador en el que trabaja Paxon y, al lado, el icono de antena con el estado de los dispositivos
3. *Barra de comandos*
4. *Consola* del canal seleccionado
5. *Área de entrada*
6. *Barra de canales*
7. *Monitor*: tramas transmitidas y recibidas en todos los canales de radio
8. *Barra de estado*: estado de la conexión seleccionada

El reparto entre consola, área de entrada y monitor se puede cambiar con el ratón.

## Consola {#console}

Cada canal tiene su propia consola.

| Color | Significado |
|---|---|
| Azul | texto recibido |
| Rojo | texto enviado |
| Negro | mensajes de estado como «Conectado con DB0XYZ» |

Un punto verde en el margen marca el comienzo de una conexión. `Ctrl` y `+` o `-` cambian el tamaño de la letra; `Ctrl` y `0` lo
restablece.

## Área de entrada {#input}

`Intro` envía la línea en la que está el cursor. Las líneas enviadas se quedan y se pueden volver a enviar con `Intro`. `Ctrl` e `Intro`
inserta una línea sin enviar.

## Barra de canales {#channels}

Cada canal admite una conexión. Se cambia con el ratón o con `F1` a `F10`. El icono muestra el estado:

- hoja gris: libre,
- hoja blanca: conectado, sin texto por leer,
- hoja amarilla: texto por leer.

El número de canales se ajusta en **Herramientas › Configuración › General**.

## Monitor {#monitor}

El monitor muestra las tramas transmitidas en rojo, las recibidas en azul y su contenido en verde:

```
[000: DB0XYZ > DL1ABC I23+]
```

Aquí, `DB0XYZ` transmite a `DL1ABC`, en el primer canal de radio, una trama I con N(R) = 2, N(S) = 3 y el bit de poll activado. La
notación completa está en [Monitor](page:monitor#line).

`F12` o **Monitor** en la barra de canales lo muestra a tamaño completo, junto con las estaciones escuchadas.

## Barra de estado {#status}

De izquierda a derecha:

| Campo | Significado |
|---|---|
| **Conectado** | estado del canal; si no, **Desconectado**, **Conectando...** o **Desconectando...** |
| vacío | transferencia o registro en curso |
| `DL1ABC` | indicativo propio en este canal |
| `DB0XYZ` | estación remota |
| **Nodo** | tipo de estación reconocido |
| `T0` | intentos seguidos sin respuesta (tries) |
| `U0` | tramas aún sin confirmar |
| `F3` | T1 (FRACK) en segundos |
| `M7` | Maxframe |
| vacío | estados como `busy`, `rbusy`, `reject` o `polling` |

Si `T` crece y `U` no baja, faltan las confirmaciones de la estación remota. La evolución en el tiempo la muestra el
[inspector de enlace](page:ax25#inspector).

## Ordenador y dispositivos {#computer}

El nombre a la derecha de la barra de menús es el ordenador en el que trabaja Paxon; «local» es el tuyo. El icono de antena muestra un
punto verde cuando todos los dispositivos están listos; si no, uno rojo. Un clic abre la lista de dispositivos.

::: more
Manejo desde otro ordenador: [Reparto entre dos ordenadores](page:remote-overview).
:::
