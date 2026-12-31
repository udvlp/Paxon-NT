La fuente, los colores, los sonidos y las notificaciones valen para la ventana y no dependen de los dispositivos ni de las conexiones.

## Fuente y colores {#display}

**Herramientas › Configuración › Pantalla**:

![La página «Pantalla» de la configuración](scene:display)

**Tamaño de fuente**
:   Del 75 al 300 por ciento para la consola, el área de entrada y el monitor, también con `Ctrl` y `+` o `-`.

**Fuente moderna**
:   Fuente escalable; sin marcar, la fuente de mapa de bits de Paxon 3.

**Apariencia**
:   **Claro**, **Oscuro** o **Como el sistema**.

Los colores se ajustan por separado para **Salida**, **Entrada** y **Monitor**; **Vista previa** muestra el resultado. **Colores
estándar** restablece los valores por defecto.

## Barra de comandos {#toolbar}

**Ver › Barra de comandos** fija los rótulos: **Texto a la derecha**, **Texto abajo** o **Solo iconos**.

## Sonidos {#sounds}

**Herramientas › Configuración › Sonidos**:

![La página «Sonidos» de la configuración](scene:sounds)

1. Elige en **Evento** la ocasión, por ejemplo «Conexión: establecida (entrante)».
2. Elige el **Sonido**: **ninguno**, **Altavoz del PC** o **Archivo WAV**.

La asignación de todos los sonidos forma un **Esquema**, que se puede guardar e intercambiar con **Guardar** y **Cargar**. Los sonidos
propios de cada estación están en la [base de datos de estaciones](page:stations#own).

## Notificaciones {#notifications}

**Paxon en segundo plano**, en la misma página, activa para cada evento una notificación del sistema operativo: conexiones,
desconexiones, fallos de enlace, `//ring`, texto recibido y transferencias de archivos. Por defecto está activada para las conexiones
entrantes y para `//ring`. Un clic en ella muestra el canal.

En Linux hace falta el gestor de notificaciones del escritorio; macOS pregunta una vez si Paxon puede mostrar notificaciones.

No aparece ninguna notificación
:   Comprueba en los ajustes del sistema el permiso de Paxon y el modo «No molestar».

## Lectores de pantalla {#screen-reader}

::: since 4.0.4070
La ventana y todos los diálogos se pueden leer y manejar con un lector de pantalla: mediante AT-SPI en Linux, con VoiceOver en macOS y
mediante UI Automation en Windows, por ejemplo con NVDA o el Narrador. Mientras Paxon está en primer plano, se lee el texto nuevo del
canal mostrado, pero no el monitor. En Paxon no hay que activar nada. En el navegador no funciona.
:::
