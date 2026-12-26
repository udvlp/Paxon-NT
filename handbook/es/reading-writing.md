Funciones de la consola y del área de entrada, registro, bloques de texto y juegos de caracteres.

## Enviar {#input}

`Intro` envía la línea en la que está el cursor. Las líneas enviadas se quedan en el área de entrada y se pueden volver a enviar.

- `Ctrl` e `Intro`: línea nueva, sin enviar.
- `Ctrl`, `Mayús` e `Intro`: enviar la línea sin el CR final.
- `^` y una letra: carácter de control, por ejemplo `^Z` (0x1A) como fin de mensaje en muchas BBS.

Las líneas pegadas desde el portapapeles no se envían hasta pulsar `Intro`.

## Desplazarse por la consola {#scroll}

La rueda del ratón, la barra de desplazamiento y `Re Pág` desplazan la consola. El texto nuevo no mueve entonces la vista. `F11` salta al
final y al área de entrada; `Tab` y `Mayús` y `Tab` cambian de un área a otra.

![Consola, área de entrada y monitor](scene:main-connected)

## Buscar y copiar {#find}

**Edición › Buscar** (`Ctrl` y `F`) busca en el área activa; `Ctrl` y `G` salta a la siguiente coincidencia. El texto seleccionado se
copia con `Ctrl` y `C`. **Edición › Borrar ventana de salida** vacía la consola del canal tras pedir confirmación.

## Registro en un archivo {#save}

**Archivo › Guardar** escribe a partir de ese momento todo el texto del canal en un archivo, hasta que se vuelve a elegir **Guardar**. La
barra de estado muestra el nombre del archivo. Se puede añadir a un archivo existente.

Si hay texto seleccionado, el comando guarda solo la selección.

## Bloques de texto {#macros}

Se pueden asignar diez textos a teclas, en **Herramientas › Configuración › Textos** a partir de «Bloque de texto 1 (Ctrl+1)».

1. `Ctrl` y `1` a `9` envía el bloque de inmediato.
2. `Ctrl`, `Mayús` y `1` a `0` lo inserta en el área de entrada.

El décimo bloque solo está disponible de la segunda forma, porque `Ctrl` y `0` restablece el tamaño de la letra.

## Eco local {#echo}

Paxon muestra por sí mismo el texto enviado. Si la estación remota devuelve un eco, desactiva **Conexión › Eco local** para ese canal.

## Hora {#timestamp}

**Hora**, en **Herramientas › Configuración › General**, antepone al texto la hora de recepción. En cualquier caso, la muestra la
descripción emergente en el margen izquierdo de la línea.

## Juego de caracteres {#charset}

Al recibir, Paxon reconoce la codificación por sí mismo. Para el envío vale **Conexión › Juego de caracteres**, en cada conexión:

| Opción | Uso |
|---|---|
| **Latin-1** | valor por defecto; BBS y terminales antiguos (Windows-1252) |
| **UTF-8** | software actual |
| **Automático** | UTF-8 en cuanto lo use la estación remota |

## Tamaño de la letra {#zoom}

`Ctrl` y `+` o `-` cambia el tamaño de la letra en la consola, el área de entrada y el monitor; `Ctrl` y `0` lo restablece. La fuente y
los colores están en [Apariencia y sonidos](page:look-sound).
