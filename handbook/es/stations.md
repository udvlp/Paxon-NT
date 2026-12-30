La base de datos de estaciones guarda de cada estación remota el nombre, el tipo y notas, además de los ajustes que difieren de los
generales.

![La base de datos de estaciones con la entrada DB0XYZ](scene:stations)

## Crear entradas {#add}

1. Elige **Herramientas › Estaciones** o **Estaciones** en la barra de comandos.
2. Haz clic en **Añadir** e introduce el indicativo.
3. Completa a la derecha los datos que quieras; valen de inmediato.

Una entrada sin SSID vale para todos los SSID del indicativo, salvo los que tengan entrada propia.

::: since 4.0.4062
Si hay una conexión en el canal activo, la entrada de la estación remota aparece seleccionada al abrir. Si no tiene ninguna, su
indicativo ya figura en el campo de entrada tras **Añadir**.
:::

## Nombre, tipo, notas {#general}

**Nombre**
:   Sustituye a `%n` en los [textos](page:texts#placeholders) y aparece en la descripción emergente del indicativo en la consola. La
    estación remota puede introducirlo ella misma con `//name`.

**Tipo**
:   **Terminal**, **BBS**, **Nodo**, **Convers** o **Cluster**. Con **Automático**, Paxon lo deduce de las primeras líneas. Del tipo
    depende que se ejecuten los [comandos remotos](page:remote-commands) y que los archivos se
    [reciban automáticamente](page:receive-files#automatic). Si se reconoce mal, fíjalo aquí.

**Notas**
:   Texto libre, por ejemplo frecuencia, operador y comandos.

**Cortafuegos**
:   Comportamiento ante conexiones de esta estación, véase [Conexiones entrantes](page:incoming#per-station).

**Idioma**
:   Idioma en el que Paxon envía sus textos a esta estación: saludo y despedida, mientras no se hayan modificado, y respuestas a los
    [comandos remotos](page:remote-commands). **Como Paxon** es el idioma del programa. Tus propios textos quedan como están.

::: since 4.0.4069
Un cambio de **Tipo** surte efecto de inmediato, también en una conexión existente con exactamente este indicativo.
:::

## Ajustes propios {#own}

Las demás páginas corresponden a las de la configuración general, pero solo valen para esta estación:

- **Contraseñas**: inicios de sesión a los que responde Paxon, véase [Contraseñas](page:passwords).
- **Textos**: saludo y despedida propios. Con **Enviar antes el texto estándar** se envía primero el texto general.
- **Control remoto**: comandos permitidos.
- **Sonidos**: con **Sonido propio**, sonidos distintos, por ejemplo al conectar.

## Quitar entradas {#remove}

**Quitar** borra la estación con todos sus datos tras pedir confirmación. La base de datos forma parte de toda
[copia de seguridad](page:backup).
