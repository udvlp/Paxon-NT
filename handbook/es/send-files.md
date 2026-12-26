**Archivo › Enviar** transfiere archivos y textos por el canal seleccionado, con uno de los protocolos binarios habituales o como texto
sin más.

## Proceso {#steps}

1. Elige el canal conectado y después **Archivo › Enviar**.
2. Elige a la izquierda **Archivo(s)** y a la derecha el protocolo; después, **Siguiente**.
3. Reúne los archivos con **Añadir**. Debajo figuran el tamaño y, si se conoce, la duración estimada: según la última transferencia en
   esta conexión o, si no, según la velocidad del canal de radio (soundmodem, módems AATiS).
4. Haz clic en **Finalizar**; los demás pasos son opcionales.

![El diálogo de envío con la elección del protocolo](scene:send)

Si hay varios archivos, se transfieren uno tras otro. La [barra de estado](page:receive-files#progress) muestra el progreso, y la
**Cola de envío** del mismo diálogo, los archivos en espera. **Detener** en la barra de comandos termina la transferencia en curso.

También puedes arrastrar archivos desde el gestor de archivos a la consola, a un canal de la barra o al diálogo de envío.

## Protocolos {#protocol}

Ambos lados deben admitir el protocolo:

| Protocolo | Características | Difusión |
|---|---|---|
| **Didadit** | suma de comprobación por bloque, reanudación tras una interrupción | Paxon y otros terminales recientes |
| **YAPP** | sumas de comprobación (YappC) y reanudación si el otro lado las admite | BPQMail y muchos programas de fuera de Alemania |
| **AutoBin** | suma de comprobación al final, sin reanudación | casi todos los terminales alemanes, DieBox, OpenBCM |
| **7Plus** | codificación como texto con corrección de errores para mensajes, véase [7Plus](page:seven-plus) | BBS |
| **GoText** | texto que el receptor guarda como archivo | algunos terminales |
| **Texto** | sin protocolo | cualquier estación remota |

## Reducir imágenes {#picture}

A 1200 bit/s, el caudal es en el mejor de los casos de algo más de 100 bytes/s; una foto de 3 MB necesitaría más de siete horas.
**Reducir imagen** convierte la imagen elegida antes de enviarla. **Lado mayor** y **Calidad** determinan el resultado; la vista previa y
la duración de la transferencia se actualizan a la vez.

![Una foto se reduce antes de enviarla](scene:shrink-picture)

El archivo original no se modifica. **Pegar imagen** toma una imagen del portapapeles.

## ZIP y división {#zip}

**Enviar como ZIP si así ocupa menos** comprime cada archivo en el que merezca la pena. La estación remota tiene que descomprimirlo.

**Dividir**, en el paso siguiente, parte los archivos grandes, por ejemplo en partes de 10 kB (formato BinSplit). Tras una interrupción
solo hay que repetir las partes que faltan. Al recibir, Paxon une por sí mismo esas partes.

## Enviar textos {#text}

1. En el primer paso, elige **Escribir texto** en lugar de **Archivo(s)**.
2. Escribe o pega el texto.
3. Para un mensaje a una BBS, escribe en el paso siguiente, en **Texto antes**, el comando, por ejemplo `s dl2abc Hello`, y en
   **Texto después**, el fin de mensaje `^Z`.
4. Haz clic en **Finalizar**.

Ambos textos se pueden guardar como **Plantillas**. En ellas, `%n` representa el nombre del archivo, `%p` el número de la parte y `%q`
el total de partes.

En el último paso, los textos se pueden [firmar con PGP](page:pgp#sign).

## Solución de problemas {#trouble}

La transferencia no comienza
:   El otro lado no conoce el protocolo o tiene desactivada la recepción automática.

**Finalizar** está en gris
:   El canal no está conectado o no se ha elegido ningún archivo.
