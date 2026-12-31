Mensajes y síntomas frecuentes con sus causas. Lo específico de un dispositivo está al final de la página correspondiente.

## Inicio del programa {#start}

«Paxon no puede iniciarse (…)»
:   Entre paréntesis figura la causa. **Abrir el registro** muestra los mensajes anteriores, **Reintentar** inicia de nuevo. Si nada de esto
    ayuda, crea un [paquete de diagnóstico](page:backup#diagnosis) e [informa del error](page:help#report).

«La instalación de Paxon está incompleta: falta …»
:   La ventana necesita un segundo programa en la misma carpeta. No se ha descomprimido con ella, se ha movido o lo ha eliminado un
    antivirus. Vuelve a [instalar](page:install) Paxon.

«La carpeta de datos … ya está en uso»
:   Otro Paxon usa la misma carpeta, por ejemplo en la sesión de otro usuario o con un segundo archivo de configuración en la misma carpeta.
    Ciérralo o pon el segundo [archivo de configuración](page:reference#command-line) en una carpeta propia.

«En este ordenador ya funciona Paxon en una versión más reciente»
:   En el ordenador hay dos versiones instaladas, por ejemplo una AppImage antigua junto a un paquete. Inicia la más reciente o
    [actualiza](page:updates) la más antigua.

Paxon se inicia sin tu configuración
:   El archivo de configuración no se podía leer. Paxon lo ha apartado como `paxon.toml.broken` y empieza con los valores por defecto. Restaura
    una [copia de seguridad](page:backup#restore), o corrige el archivo y devuélvele su nombre con Paxon cerrado.

## Establecimiento de la conexión {#connecting}

**Conectando...** sin resultado
:   El `SABM` queda sin respuesta. Comprueba en el [monitor](page:monitor) si recibes la estación remota y después la frecuencia, el
    desplazamiento, el indicativo con SSID, el PTT y la desviación.

«Fallo de enlace. Desconectado de …»
:   Se han agotado los intentos porque la estación remota ha dejado de confirmar.

«Ocupado. Desconectado de …»
:   La estación remota ha rechazado con `DM`: ningún canal libre, SSID desconocido o acceso bloqueado.

«No hay ningún dispositivo disponible.»
:   En **Herramientas › Configuración › Dispositivos** no hay ningún dispositivo; véase [Elegir el dispositivo](page:choose-device).

«Todos los canales están ocupados.»
:   Corta una conexión o aumenta en **Herramientas › Configuración › General** el número de **Canales**.

«No hay ningún SSID libre.»
:   Ya hay conexiones con esta estación remota con todos los SSID habilitados. Habilita más en el indicativo.

## Dispositivos {#devices}

La causa está en **Herramientas › Configuración › Dispositivos**, en la columna **Estado**.

«No se ha indicado ningún puerto»
:   Elige el puerto serie en las **Propiedades**.

«COM3: …» o «/dev/ttyUSB0: …»
:   El puerto no se puede abrir; detrás figura el mensaje del sistema operativo. O no existe, o lo ocupa otro programa (Windows: «Acceso
    denegado»), o en Linux falta el [permiso](page:devices#serial-ports).

«El TNC no responde»
:   Comprueba la alimentación, el cable, la velocidad y si el tipo de dispositivo corresponde al firmware del TNC.

«… ocupado por otro dispositivo con otros ajustes»
:   Dos dispositivos usan el mismo puerto con distinta velocidad o distinto handshake RTS/CTS.

«Dispositivo de sonido … no encontrado»
:   La tarjeta de sonido falta o tiene otro nombre; véase [Soundmodem](page:soundmodem#trouble).

«No se ha indicado ninguna estación remota», «No se ha encontrado la dirección …»
:   Comprueba la dirección del dispositivo [AXUDP](page:axudp#trouble).

«El servidor no responde (comprobar usuario y contraseña)»
:   El servidor [AGWPE](page:agwpe#trouble) no está en marcha o pide identificarse.

«KISS sobre TCP» no llega a estar listo
:   Dire Wolf no está en marcha o su `KISSPORT` no coincide con el puerto introducido; véase [KISS sobre TCP](page:direwolf#trouble).

## Uso {#daily}

Los acentos y la ñ se muestran mal
:   Cambia para la conexión **Conexión › Juego de caracteres**; véase [Juego de caracteres](page:reading-writing#charset).

El texto propio aparece dos veces
:   La estación remota envía un eco. Desactiva **Conexión › Eco local**.

El monitor queda vacío
:   Comprueba el filtro en su barra de estado y después el squelch, el nivel y el puerto del dispositivo.

`//help` queda sin respuesta
:   La estación remota está clasificada como BBS o digipeater. Pon su tipo en **Terminal**; véase
    [Estaciones](page:stations#general).

Un archivo no se recibe
:   Véase [Recibir archivos](page:receive-files#trouble).

En Linux, la ventana es demasiado pequeña o demasiado grande
:   En Wayland vale la escala de la pantalla; en X11, la resolución de fuentes `Xft.dpi` del escritorio (120 es 125 %, 192 es 200 %) y, sin
    ella, 100 %. La variable de entorno `WINIT_X11_SCALE_FACTOR` fija el factor, por ejemplo `2`; con `randr` sigue el tamaño de la pantalla.
    `paxon.log` indica el factor y su origen.

## Preguntas generales {#questions}

Uso en paralelo con Paxon 3
:   Ambos programas pueden estar instalados y funcionar a la vez, pero no usar el mismo puerto. Véase
    [Cambio desde Paxon 3](page:from-paxon3).

Licencia
:   Paxon NT es software libre; el código fuente está en [GitHub](https://github.com/udvlp/Paxon-NT).

`paxon-core`
:   El proceso que se encarga de los dispositivos y las conexiones. Empieza y termina con el programa.

Transmisión de datos a Internet
:   Solo a través de dispositivos como [AXUDP](page:axudp), al buscar [versiones nuevas](page:updates#automatic) y, si está configurado, hacia
    un [Paxon en otro ordenador](page:remote-overview). El manual lo abre tu navegador.

Dispositivos móviles
:   La aplicación Paxon Remote maneja un Paxon en otro ordenador.

Paxon en el navegador
:   La ventana funciona también en un navegador de escritorio y maneja entonces un Paxon en otro ordenador; véase
    [La ventana en el navegador](page:browser).

## Abreviaturas {#glossary}

AFSK, FSK
:   (Audio) Frequency Shift Keying, modulación por desplazamiento de frecuencia. AFSK conmuta tonos de audio (300 y 1200 bit/s); FSK según
    G3RUH, directamente la portadora (9600 bit/s).

DAMA
:   Demand Assigned Multiple Access: el digipeater asigna el canal a las estaciones mediante polling.

DCD
:   Data Carrier Detect, la detección de un canal ocupado.

FEC
:   Corrección de errores hacia delante, en packet radio FX.25 e IL2P.

FRACK, T1
:   Tiempo de espera de una confirmación hasta la repetición.

HAMNET
:   Red IP de los radioaficionados con radioenlaces propios.

Maxframe
:   Número máximo de tramas I sin confirmar.

Persistencia, slottime
:   Acceso al canal por p-persistencia: con el canal libre se transmite con la probabilidad (persistencia + 1) / 256; si no, se vuelve a decidir
    tras un slottime.

SRTT
:   Smoothed Round Trip Time, tiempo de ida y vuelta suavizado; de él deduce Paxon T1.

TXDELAY, TXTAIL
:   Tiempo entre la activación del transmisor y la primera trama, y tiempo tras la última.

## Informar de errores {#report}

1. Anota la versión que figura en **Info › Acerca de**.
2. Guarda con **Archivo › Copia de seguridad** un [paquete de diagnóstico](page:backup#diagnosis).
3. Describe en [GitHub](https://github.com/udvlp/Paxon-NT/issues) los pasos, el comportamiento esperado y el real, y el texto exacto del
   mensaje.

El paquete de diagnóstico contiene indicativos y direcciones y no debe ir en un informe público. Menciona solo que lo tienes.
