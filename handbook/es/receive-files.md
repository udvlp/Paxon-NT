Paxon reconoce el comienzo de una transferencia por la cabecera del protocolo y guarda el archivo en la carpeta de recepción.

## Progreso {#progress}

La barra de estado muestra la barra de progreso, el nombre del archivo y el tamaño:

![Llega un archivo: 42 por ciento](scene:transfer#marks)

La barra (1) corresponde al canal seleccionado; las transferencias de otros canales siguen su curso con independencia de ella. Al final,
Paxon reproduce un sonido e indica en la consola dónde ha guardado el archivo. **Detener** en la barra de comandos termina la recepción.

## Carpeta de recepción {#folder}

La carpeta figura en **Herramientas › Configuración › Archivos**, en **Recibidos**; por defecto es la carpeta de descargas. Los archivos
existentes no se sobrescriben; otro con el mismo nombre se llama, por ejemplo, `Antenna (1).jpg`.

## Recepción automática {#automatic}

Se reconocen Didadit, YAPP, AutoBin, 7Plus y GoText. En la misma página se fija cuándo empieza la recepción:

| Ajuste | Significado |
|---|---|
| **siempre** | con cualquier estación |
| **no desde BBS/nodos** | solo con terminales, no con BBS ni digipeaters |
| **nunca** | la recepción no empieza |

Lo que cuenta es el tipo de estación que Paxon reconoce o que tú fijas en la [base de datos de estaciones](page:stations#general).

## Reanudación tras una interrupción {#resume}

Los archivos incompletos de Didadit y YAPP se conservan 30 días. Si se vuelve a enviar el mismo archivo, la transferencia continúa donde
se interrumpió; con YAPP, el otro lado tiene que admitirlo. AutoBin siempre empieza desde el principio.

## Archivos divididos {#parts}

Paxon une los archivos divididos en cuanto tiene todas las partes. Lo mismo vale para 7Plus, incluida la
[corrección de errores](page:seven-plus#damaged).

## Solución de problemas {#trouble}

En la consola aparecen datos binarios
:   La recepción no se ha iniciado. Comprueba **Recepción automática** y el tipo de estación, y pide que te vuelvan a enviar el archivo.

La transferencia se atasca
:   Comprueba el trayecto en el [monitor](page:monitor) o en el [inspector de enlace](page:ax25#inspector). `REJ` frecuentes y tramas I
    repetidas apuntan a errores de transmisión o colisiones.

::: warning
Las sumas de comprobación protegen la transferencia, no el contenido. Abre programas y documentos solo si su origen es de confianza.
:::
