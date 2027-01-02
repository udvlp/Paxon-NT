Las estaciones conectadas controlan Paxon con líneas que empiezan por `//`: piden información de la estación, hacen sonar un aviso o
acceden a archivos compartidos. Qué comandos están permitidos se ajusta en general y para cada estación.

## Ejemplos {#example}

```
//h                 lista de los comandos permitidos
//i                 información de la estación
//ri                aviso sonoro en tu ordenador
//r report.txt      enviar un archivo
//q                 texto de despedida y desconexión
```

Las respuestas empiezan por `<Paxon>:`. No se distingue entre mayúsculas y minúsculas, y los comandos se pueden abreviar.

Solo se ejecutan comandos de estaciones del tipo **Terminal** y de las de tipo desconocido. Con BBS y digipeaters no tienen efecto, para
que los mensajes que leas no desencadenen comandos. El tipo se fija en la [base de datos de estaciones](page:stations#general).

## Lista de comandos {#commands}

| Comando | Abreviatura | Efecto | Por defecto |
|---|---|---|---|
| `//help` | `//h` | muestra los comandos permitidos | activado |
| `//info` | `//i` | envía la información de la estación | activado |
| `//news` | `//ne` | envía las novedades | activado |
| `//name Anna` | `//n` | guarda el nombre en la base de datos de estaciones | activado |
| `//echo text` | `//e` | devuelve el texto | activado |
| `//rtt` | `//rt` | mide el tiempo de ida y vuelta (RTT) | activado |
| `//mheard` | `//mh` | muestra las diez últimas estaciones escuchadas | activado |
| `//time` | `//ti` | muestra la fecha y la hora, también en UTC | activado |
| `//uptime` | `//up` | muestra el tiempo en marcha del programa | activado |
| `//ring` | `//ri` | hace sonar el aviso | activado |
| `//version` | `//v` | muestra la versión del programa | activado |
| `//comp on` | `//comp` | activa la [compresión](page:remote-commands#compression) de la conexión, `off` la desactiva | activado |
| `//sid` | `//sid` | envía el identificador del programa (SID) | activado |
| `//binmode` | `//bin` | muestra o elige el protocolo binario: `didadit`, `autobin` | activado |
| `//quit` | `//q` | envía el texto de despedida y desconecta | activado |
| `//disconnect` | `//dis` | desconecta sin texto de despedida | activado |
| `//sys` | `//sys` | inicio de sesión como sysop, requisito para `//delete` | activado |
| `//dir` | `//dir` | muestra el contenido de la carpeta compartida | desactivado |
| `//cd folder` | `//cd` | cambia de subcarpeta | desactivado |
| `//read file` | `//r` | envía un archivo | desactivado |
| `//delete file` | `//del` | borra un archivo, solo después de `//sys` | desactivado |
| `//cstatus` | `//cs` | muestra las conexiones existentes | desactivado |
| `//activity` | `//ac` | muestra el tiempo desde la última entrada | desactivado |

::: since 4.0.4074
Si has establecido tú la conexión, `//echo` antepone `> ` al texto, salvo que empiece por `//`. Así, un mensaje que leas en una BBS no
reconocida no puede desencadenar allí ningún comando.
:::

## Compresión {#compression}

Con `//comp on` también tú puedes pedir a la estación remota que a partir de entonces comprima cada trama I; Paxon comprime igualmente las
suyas. `//comp off` lo termina. El método es el de TNT y LinPac y ahorra cerca de un tercio en textos.

## Permisos {#allow}

![La página «Remoto» de la configuración](scene:remote-commands)

*En general*
:   **Herramientas › Configuración › Control remoto**

*Por estación*
:   **Herramientas › Estaciones**, página **Control remoto**, con prioridad sobre el ajuste general. Una entrada sin SSID puede bloquear
    comandos para todos los SSID, pero no permitirlos.

Los textos de `//info`, `//news` y `//quit` están en **Herramientas › Configuración › Textos**.

## Acceso a archivos {#files}

1. Fija la carpeta compartida en **Herramientas › Configuración › Archivos**, en **Control remoto**. Por defecto es «Paxon» en la carpeta de
   documentos.
2. Permite `dir`, `cd` y `read`, en general o para determinadas estaciones.

El acceso se limita a esta carpeta y sus subcarpetas.

## Inicio de sesión de sysop {#sysop}

`//delete` exige iniciar sesión con `//sys`. La contraseña se introduce en la estación que debe iniciar sesión:
[Contraseñas](page:passwords#add), **Tipo** **Sysop**, **Método** `MD5`. El otro lado necesita la misma contraseña.

A `//sys`, Paxon envía un desafío de diez cifras. El otro lado responde en un plazo de cinco líneas con el hash MD5 de las cifras y la
contraseña; Paxon lo calcula por sí mismo. Tras tres intentos fallidos, el inicio de sesión queda bloqueado en esa conexión.

## Seguridad {#security}

- AX.25 no autentica los indicativos. Por eso, los permisos por estación no protegen frente a un indicativo de origen falsificado.
- El desafío y la respuesta de `//sys` se pueden leer en el canal y permiten ataques sin conexión. Usa una contraseña larga que solo sirva
  para esto.
- Con más de 100 tramas en la cola de transmisión, Paxon ignora más comandos.
