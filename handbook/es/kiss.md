En modo KISS, el TNC se encarga del módem, de HDLC y del acceso al canal; la capa 2 funciona en Paxon. Casi todos los TNC admiten KISS,
también los integrados en algunos equipos de radio.

::: since 4.0.4070
El tipo de dispositivo se llama `KISS serie`; hasta la versión 4.0.4069 era `KISS`.
:::

Si hay firmware 6PACK para el TNC, es preferible [6PACK](page:sixpack): el TNC comunica entonces la DCD y el estado de transmisión en
tiempo real, y Paxon detecta si responde.

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2 y clónicos, por ejemplo TNC2C, TNC2H, PacComm Tiny-2, MFJ-1270 | se conmutan con una [plantilla](page:kiss#kiss-mode) |
| Kantronics KPC-3, KPC-3 Plus, KPC-9612 | se conmutan con `INTFACE KISS` y `RESET` |
| TNC3S y TNC31S | con software KISS; con dos módems, un dispositivo para cada uno con su propio **Puerto KISS** |
| SCS PTC-II, Tracker y DR-7800 | se conmutan con `@K` |
| NinoTNC N9600A | siempre en modo KISS, 57600 baudios por USB |
| Mobilinkd TNC3 y TNC4 | siempre en modo KISS, por USB |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | TNC integrado, véase [Kenwood](page:kiss#kenwood) |

Los datos se basan en la documentación de los fabricantes; no todos los dispositivos se han probado con Paxon NT.

## Requisitos {#needs}

- TNC con modo KISS, conectado al equipo de radio,
- puerto serie o adaptador USB,
- la velocidad del terminal del TNC.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `KISS serie`.
2. Elige [**Puerto serie**](page:devices#serial-ports) y **Velocidad**.
3. Si el TNC no arranca en modo KISS, introduce en la página **Modo KISS** los comandos para conmutarlo, véase abajo.
4. Haz clic en **OK** y después en **Aplicar**.

## Conmutación al modo KISS {#kiss-mode}

Al abrir el dispositivo, Paxon puede enviar comandos al intérprete de comandos del TNC, y de nuevo si el TNC vuelve a caer en él:

![La página «Modo KISS» con la plantilla para un TNC2](scene:kiss-mode)

1. Elige una **Plantilla**, por ejemplo «TNC2 (TAPR)» o «TNC2 (TheFirmware)».
2. **Insertar** pone sus comandos en **Líneas antes del uso**. Se pueden modificar y completar, un comando por línea.
3. **Salir de KISS al cerrar** devuelve al final el TNC a su modo anterior.

## Equipos Kenwood {#kenwood}

TH-D72, TH-D74, TH-D75 y TM-D710 tienen un TNC integrado que aparece como puerto serie.

1. Añade un dispositivo `KISS serie` con ese puerto.
2. Elige en la página **Modo KISS** la plantilla del equipo.
3. Ajusta **Banda de datos** y **Velocidad radio (bit/s)** (1200 o 9600) y haz clic en **Insertar**.
4. Haz clic en **OK** y después en **Aplicar**.

La frecuencia se ajusta en el propio equipo, en la banda de datos. Las plantillas se han hecho según los manuales de Kenwood y aún no se
han probado con los equipos; los comentarios son bienvenidos.

::: since 4.0.4074
También hay una plantilla para el TNC integrado del TS-2000. La banda de datos y el propio TNC se ajustan en el equipo:

| Menú | Ajuste |
|---|---|
| 46 | banda de datos: MAIN o SUB |
| 47 | velocidad radio: 1200 o 9600, como en la plantilla |
| 55 | ON enciende el TNC, la pantalla muestra «PKT» |
| 56 | velocidad del conector COM, como **Velocidad (baudios)** en Paxon |

Mientras el menú 55 esté en ON, ningún otro programa puede controlar el equipo por el conector COM.
:::

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Puerto KISS** | puerto de radio en los TNC con varios módems; si no, 0; un dispositivo por puerto |
| **Suma de verificación KISS** | protege la línea serie: una trama dañada en ella se descarta y la capa 2 la repite; el TNC debe admitir el mismo método (SMACK, o RMNC como en FlexNet) |
| **TXDELAY** | tiempo tras activar el transmisor, en unidades de 10 ms; 25 son 250 ms |
| **Enviar parámetros al TNC** | transfiere TXDELAY, Persistencia y Slottime al TNC; sin marcar, valen los del propio TNC |
| **Handshake RTS/CTS** | control de flujo por hardware, solo si el TNC lo admite |

::: since 4.0.4065
**El TNC avisa del fin de la transmisión (ACKMODE)** hace que el TNC confirme cada trama en cuanto se ha transmitido. T1 no empieza hasta
ese momento, aunque el TNC espere mucho tiempo a que el canal quede libre; sin ACKMODE, Paxon lo estima a partir de la longitud y la
velocidad radio. El TNC debe admitir ACKMODE, como el NinoTNC. Si las confirmaciones no llegan, Paxon vuelve a transmitir sin ACKMODE. No
es posible junto con una suma de verificación KISS. La función aún no se ha probado con un TNC.
:::

## Solución de problemas {#trouble}

«Error» con el nombre del puerto
:   El puerto no existe, lo ocupa otro programa o, en Linux, falta el [permiso](page:devices#serial-ports).

**Listo**, pero no se recibe nada
:   KISS no tiene respuesta de vuelta, así que Paxon no puede detectar un TNC mudo. Comprueba la velocidad y el modo KISS. Si el indicador
    DCD del TNC no reacciona, la causa está en el squelch, el nivel de audio o el cable.

El transmisor no se activa
:   Comprueba la línea de PTT. Con la DCD permanentemente activa, el TNC no transmite.
