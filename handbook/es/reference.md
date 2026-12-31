Teclas, [carpetas y archivos](page:reference#files) y [opciones de la línea de comandos](page:reference#command-line). En macOS, `Cmd`
equivale a la tecla `Ctrl`.

## Canales {#channels}

| Tecla | Efecto |
|---|---|
| `F1` a `F10` | canales 1 a 10 |
| `Mayús` y `F1` a `F10` | canales 11 a 20 |
| `Ctrl` y `F1` a `F10` | canales 21 a 30 |
| `F12` | monitor y estaciones escuchadas |
| `Esc` | línea de comandos: `c DB0XYZ` conecta, `d` desconecta |

## Área de entrada {#input}

| Tecla | Efecto |
|---|---|
| `Intro` | envía la línea en la que está el cursor |
| `Ctrl` e `Intro` | línea nueva sin enviar |
| `Ctrl`, `Mayús` e `Intro` | envía la línea sin el CR final |
| `Ctrl` y `1` a `9` | envía el bloque de texto 1 a 9 |
| `Ctrl`, `Mayús` y `1` a `0` | inserta el bloque de texto 1 a 10 en el área de entrada |

## Consola {#output}

| Tecla | Efecto |
|---|---|
| `Tab` | de la consola al área de entrada |
| `Mayús` y `Tab` | del área de entrada a la consola |
| `Re Pág`, `Av Pág` | una página atrás o adelante |
| `Ctrl` y `Re Pág`, `Av Pág` | una línea atrás o adelante |
| `Ctrl` e `Inicio`, `Fin` | al principio o al final |
| `Ctrl` y `F` | buscar |
| `Ctrl` y `G` | buscar siguiente |
| `Ctrl` y `+`, `-` | letra más grande o más pequeña |
| `Ctrl` y `0` | tamaño de letra ajustado |
| `Ctrl` y `E` | activa o desactiva el eco local |
| `Ctrl` y `H` | muestra datos de la conexión |

## Listas de la BBS {#mailbox}

| Tecla | Efecto |
|---|---|
| `F11` | a la última lista; de nuevo: al final |
| `R` o barra espaciadora | marca el mensaje para leer |
| `E` | marca el mensaje para borrar |
| `Intro` | envía los comandos de las marcas |
| `Ctrl` y `Flecha arriba`, `Flecha abajo` | lista anterior o siguiente |

## Editar texto {#edit}

| Tecla | Efecto |
|---|---|
| `Ctrl` y `C` | copiar |
| `Ctrl` y `X` | cortar |
| `Ctrl` y `V` | pegar |
| `Ctrl` y `A` | seleccionar todo |

## En los diálogos {#dialogs}

| Tecla | Dónde | Efecto |
|---|---|---|
| `F1` a `F12` | **Conectar** | elige el canal de radio |
| `Ctrl` y `Flecha arriba`, `Flecha abajo` | lista de dispositivos | mueve el dispositivo |
| `Insert`, `Supr` | lista de estaciones | añade una estación o la quita |
| `Intro` | estaciones escuchadas | abre **Conectar** con la estación |

::: since 4.0.4058
`F1` abre en el navegador la página del manual sobre el diálogo o sobre la página que este muestra; **Info › Manual**, el índice. En
**Conectar** y **Enviar**, `F1` elige un canal como en la ventana principal.
:::

Las letras subrayadas son teclas de acceso: `Alt` y `A` abre el menú **Archivo**. En macOS no existen.

::: since 4.0.4064
Las columnas de una lista se cambian de sitio arrastrando su encabezado con el ratón; la línea entre dos encabezados cambia el ancho.
Paxon recuerda el orden.
:::

## Experimentos {#experiments}

**Herramientas › Configuración › Avanzado › Experimentos** activa funciones que aún están a prueba. Pueden cambiar o desaparecer. Un
experimento vale para el core y, por tanto, para todas sus ventanas.

El diálogo indica qué hace cada experimento. Una casilla en gris significa que el core conectado no contiene el experimento; el texto de
debajo indica en qué ordenador funciona. Al desactivar un experimento, **Aplicar** quita también lo que se configuró con él.

## Carpetas y archivos {#files}

La configuración y los datos están en una carpeta:

| Sistema | Carpeta |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

| Archivo o carpeta | Contenido |
|---|---|
| `paxon.toml` | indicativos, dispositivos, canales, textos, carpetas, experimentos |
| `client.toml` | apariencia, sonidos, notificaciones, pantalla de inicio, búsqueda de versiones nuevas |
| `state.toml`, `client.state.toml` | conexiones guardadas, posiciones de las ventanas, últimas entradas usadas |
| `paxon.toml.bak` | configuración anterior a una conversión o importación |
| `paxon.toml.broken` | configuración que no se podía leer; Paxon empieza entonces con los valores por defecto |
| `paxon-cores.toml` | otros ordenadores en los que trabaja este Paxon, con sus claves |
| `paxon-clients.toml`, `paxon-relay.key` | claves de los ordenadores permitidos, clave para el relé |
| `paxon-mailbox` | mensajes y usuarios de la [BBS de PaxNet](page:paxnet-mailbox) |
| `paxon-paxnet.state` | conexiones de PaxNet entre el final y el siguiente inicio |
| `paxon-convers.toml` | lo que los visitantes han ajustado en el [convers](page:convers): `/personal`, ancho, juego de caracteres |
| `paxon-axudp-10093.state` | estaciones del [acceso de usuarios AXUDP](page:axudp-users) con sus direcciones; en lugar de 10093, su puerto UDP |
| `Database` | base de datos de estaciones |
| `Station Keys` | claves PGP públicas de las estaciones |
| `Sound` | sonidos |
| `Text Buffers` | texto de las consolas y contenido de las áreas de entrada |
| `Incomplete Files` | archivos incompletos para la reanudación |
| `Backups` | estado anterior a la restauración de una [copia de seguridad](page:backup) |
| `paxon.log`, `paxon-core.log` | registros; con la extensión `.old`, el anterior |

Los archivos recibidos están en la [carpeta de recepción](page:receive-files#folder). Cierra Paxon antes de modificar archivos a mano.

::: warning
La carpeta contiene contraseñas y claves sin cifrar. Para informar de un error, entrega solo el
[paquete de diagnóstico](page:backup#diagnosis).
:::

## Línea de comandos {#command-line}

Opciones de `paxon`:

| Opción | Efecto |
|---|---|
| `--config test.toml` | usa este archivo de configuración, por ejemplo para un segundo indicativo |
| `--lang EN` | inicia en este idioma: `DE`, `EN`, `FR`, `ES`, `IT`, `PT` o `NL` |
| `--import-registry` | importa de nuevo la configuración de [Paxon 3](page:from-paxon3) |
| `--import-reg old.reg` | la importa de una exportación del Editor del Registro |
| `--version` | muestra la versión |

Cada archivo de configuración tiene sus propios archivos acompañantes; con `test.toml` son `test.client.toml`, `test.state.toml` y
`test.client.state.toml`. Con distintos archivos de configuración en carpetas separadas, Paxon puede funcionar varias veces. En macOS, el
programa está en `Paxon.app/Contents/MacOS`.

## Paxon sin ventana {#core}

`paxon-core` se encarga de los dispositivos y las conexiones y normalmente lo inicia la ventana. Llamarlo directamente está pensado para
ordenadores sin entorno gráfico:

| Opción | Efecto |
|---|---|
| `--config FILE` | usa este archivo de configuración |
| `--listen ADDRESS` | acepta en esta dirección conexiones de ventanas de otros ordenadores, por defecto en el puerto 7040 |
| `--foreground` | muestra el registro también en el terminal |
| `--install-service`, `--uninstall-service` | instala o elimina el core como servicio |
| `--service-status` | muestra el estado del servicio |
| `--system`, `--user` | elige el servicio de todo el sistema o el del usuario |
| `--take-data FILE` | entrega al servicio del sistema los datos de esta configuración |
| `--replace-data` | sustituye los datos que el servicio ya tenga; se quedan en la subcarpeta `before <fecha>` |
| `--setup-paxnet` | configura PaxNet mediante preguntas |
| `--edit` | abre la configuración en un editor y la comprueba antes de aplicarla |
| `--check` | comprueba la configuración sin cambiarla |
| `--list-devices` | muestra los puertos serie, módems y tarjetas de sonido |
| `--status` | muestra el estado del core en marcha; con `--json`, legible por máquina |
| `--node CALLSIGN` | abre el prompt de PaxNet como sysop |
| `--add-client NAME` | genera una clave para otro ordenador; con `--qr`, también como código QR |
| `--remove-client NAME`, `--clients` | revoca una clave; muestra todas las claves |
| `--relay URL` | fija el relé por el que se llega al core; `off` lo desactiva |
| `--backup FILE` | crea una copia de seguridad; con `--with-texts` incluye los textos, con `--with-keys`, las contraseñas y claves |
| `--restore FILE` | restaura una copia de seguridad; con `--with-keys`, también las claves para otros ordenadores y para el relé, solo si este ordenador sustituye al de la copia |
| `--diagnosis FILE` | escribe un paquete de diagnóstico |
| `--install-update VERSION` | instala en Linux esta versión o, con `latest`, la más reciente |
| `--version`, `--help` | muestra la versión o la ayuda |

::: since 4.0.4069
`--without-mail` omite los mensajes de la BBS de PaxNet con `--backup` y deja como están los existentes con `--restore`.
:::

::: since 4.0.4060
`--setup-core` pregunta por el acceso para otros ordenadores, en la red local o a través de un relé, y configura el servicio, véase
[Servidor y Raspberry Pi](page:server#service). Trabaja con la misma configuración que `--setup-paxnet`.
:::

::: since 4.0.4061
`--self-update` instala la versión más reciente a través del core en ejecución, sin derechos de administrador si es el servicio del sistema,
véase [Actualización](page:server#update). Si no se ejecuta ningún core, sustituye él mismo una AppImage o la aplicación de macOS, inicia el
instalador en Windows y exige `sudo` con los paquetes de Linux. No actualiza un ZIP ni un `tar.gz`.
:::

::: since 4.0.4066
`--check --ports` comprueba los dispositivos del core en marcha sin transmitir e indica el remedio para cada punto, véase
[Comprobar](page:devices#check). La salida está en inglés; los códigos de salida son los de `--status`: 0 sin errores, 1 con errores, 2 sin
core en marcha.
:::

::: since 4.0.4071
`paxon-core --api` y `--mcp` conectan scripts y agentes de IA con el core en marcha, `--files CARPETA` les abre una carpeta para archivos,
`--access ARCHIVO` lleva al core de otro ordenador con la línea de acceso de ese archivo, véase [Scripts y agentes de IA](page:scripts).
:::

`--status` y `--node` usan el core en marcha del usuario o, si no hay, el del servicio del sistema, y no inician ninguno. `--setup-paxnet` y
`--edit` trabajan con la configuración del servicio del sistema (macOS: la del usuario); todas las demás, sin `--system`, con la del usuario.
`--listen` vale en esta ejecución en lugar de `listen` en el archivo de configuración; junto con `--install-service`, de forma permanente.
`--install-service --system` reinicia un servicio que ya está en marcha.

Los paquetes de Linux contienen una página de manual: `man paxon-core`.

La instalación de un ordenador sin entorno gráfico se describe en [Servidor y Raspberry Pi](page:server) y en
[PaxNet sin escritorio](page:paxnet-headless).
