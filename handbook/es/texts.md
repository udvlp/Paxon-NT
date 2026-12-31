En **Herramientas › Configuración › Textos** están los textos que Paxon envía automáticamente, en respuesta a comandos remotos o al pulsar
una tecla.

## Lista de textos {#which}

| Texto | Cuándo se envía |
|---|---|
| **Saludo** | al establecerse una conexión entrante |
| **Saludo (ausente)** | en su lugar, mientras no haya conectada a Paxon ninguna ventana ni Paxon Remote; vacío: **Saludo** |
| **Despedida (//Q)** | con `//quit` |
| **Información sobre la estación (//I)** | con `//info`: lo habitual son ubicación, equipo y antena |
| **Novedades (//NE)** | con `//news` |
| «Bloque de texto 1» a «Bloque de texto 10» | al [pulsar una tecla](page:reading-writing#macros) |

Los demás textos no se envían si están vacíos; a `//info` y `//news` les sigue entonces un aviso que lo indica.

El campo de entrada solo divide las líneas largas en la pantalla. Los finales de línea y las líneas vacías se envían tal como se han puesto
con la tecla Intro.

## Variables {#placeholders}

`%n` representa el nombre de la estación remota según la [base de datos de estaciones](page:stations) o, si no lo hay, su indicativo; `%%`,
un signo de porcentaje.

## Textos por estación {#per-station}

1. Elige en **Herramientas › Estaciones** la estación y la página **Textos**.
2. Elige el texto e introduce la versión propia.
3. **Enviar antes el texto estándar** determina si el texto general va delante o se sustituye.

## Acentos y longitud {#style}

Si no se ajusta otra cosa, los textos salen en Windows-1252. Los terminales con otro juego de caracteres muestran mal las letras
acentuadas; para ellos, lo seguro son las letras sin acento.

Una pantalla de 2000 caracteres ocupa el canal unos 15 segundos a 1200 bit/s, sin contar confirmaciones ni repeticiones. Procura que los
textos que se envían automáticamente sean cortos.
