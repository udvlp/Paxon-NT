::: since 4.0.4071
Los scripts y agentes de IA manejan el core en marcha con `paxon-core`: leer el estado, establecer conexiones, intercambiar texto y archivos,
desconectar. `paxon-core --mcp` habla el Model Context Protocol (MCP) para agentes de IA, `paxon-core --api` líneas JSON para scripts. Ambos
tienen las mismas funciones y trabajan por la entrada y la salida estándar; no se abre ningún puerto.
:::

::: warning
Todo lo que envía un script o un agente sale enseguida y sin preguntar por los canales de radio, con tu indicativo. Tú respondes de cada
transmisión. Deja transmitir a un agente solo bajo supervisión y confirma sus llamadas una a una si lo ofrece.
:::

## Requisitos {#needs}

- Un core en marcha en el mismo ordenador, con ventana o [sin ella](page:without-window), o en [otro ordenador](page:scripts#remote).
- `paxon-core` está junto al programa: en Linux en la ruta de búsqueda, en macOS en `/Applications/Paxon.app/Contents/MacOS`, en Windows en la
  carpeta del programa, por ejemplo `C:\Program Files\Paxon`.

## Agente de IA {#agent}

Añade Paxon en el agente como servidor MCP del tipo *stdio*, comando `paxon-core`, argumento `--mcp`. Muchos agentes leen para ello un archivo
de esta forma:

```
{
  "mcpServers": {
    "paxon": {
      "command": "paxon-core",
      "args": ["--mcp"]
    }
  }
}
```

En macOS y Windows, `command` necesita la ruta completa, en Windows con barras invertidas dobles. Después el agente ve las
[funciones](page:scripts#functions) como herramientas. Un encargo es, por ejemplo: *Conéctate con DB0XYZ, lee la lista de los mensajes nuevos y
desconecta.*

Una llamada espera 50 segundos como máximo; si una respuesta tarda más, el agente sigue leyendo. El core solo tiene que estar en marcha con la
primera llamada.

## Script {#script}

`paxon-core --api` lee un objeto JSON por línea y responde con una línea. `do` nombra la función; `id` es libre y vuelve en la respuesta:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

En caso de error, `ok` es `false` y `error` da el motivo. Pueden correr varias llamadas a la vez; sus respuestas llegan entonces en el orden en
que están listas. Un ejemplo en Python:

```
import json, subprocess

paxon = subprocess.Popen(["paxon-core", "--api"], encoding="utf-8",
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def do(name, **args):
    print(json.dumps({"do": name, **args}), file=paxon.stdin, flush=True)
    answer = json.loads(paxon.stdout.readline())
    if not answer["ok"]:
        raise RuntimeError(answer["error"])
    return answer

c = do("connect", call="DB0XYZ")
do("read", channel=c["channel"], after=c["next"], until="=>", wait=60)
r = do("send", channel=c["channel"], text="L 10", until="=>", wait=120)
print("".join(b["text"] for b in r["text"] if b["kind"] == "received"))
do("disconnect", channel=c["channel"])
```

`{"do":"help"}` muestra todas las funciones con sus parámetros. Tras `{"do":"events","on":true}` aparecen entre las respuestas líneas con
`event`: `connected`, `disconnected` y `text`, también para conexiones entrantes. Cuando termina la entrada, las llamadas pendientes aún
reciben respuesta. El código de salida es 0, 1 si termina el core, 2 si no hay ninguno en marcha.

## Funciones {#functions}

| Función | Efecto | transmite |
|---|---|---|
| `status` | indicativos propios, dispositivos con canales de radio y estado, PaxNet | |
| `channels` | conexiones actuales con su canal | |
| `read` | texto de un canal | |
| `monitor` | tramas de los canales de radio, filtradas por indicativo (`calls`) y dispositivo (`port`); están disponibles las últimas 2000 | |
| `heard` | estaciones escuchadas | |
| `stations` | base de datos de estaciones, sin contraseñas | |
| `paxnet` | vecinos, destinos y visitantes de PaxNet | |
| `connect` | establecer una conexión; `call` también con digipeaters: `DL1ABC via DB0XYZ` | sí |
| `send` | enviar texto y, si se quiere, leer enseguida la respuesta | sí |
| `disconnect` | desconectar cuando se haya enviado todo; con `now`, de inmediato | sí |
| `ping` | una trama `TEST` sin conexión | sí |
| `send_file` | enviar un archivo, solo con `--files` | sí |
| `received_file` | mostrar y traer archivos recibidos, solo con `--files` | |

`port` es un número o nombre de `status` y sobra si solo hay un dispositivo listo. `my_call` tiene que ser un indicativo propio de la
configuración. El puerto `paxnet` lleva al nodo de esta estación, con los derechos del sysop. Son posibles como máximo diez llamadas de
`connect` y `ping` por minuto.

Las conexiones que ha establecido un script o un agente terminan con él. Todas las demás puede leerlas, usarlas y cortarlas, también las de una
ventana; la ventana muestra lo que envía. Las conexiones, los pings y las entradas constan en el archivo `paxon-core.log`.

## Leer texto {#text}

`read` y `send` entregan el texto en bloques: `received` de la estación remota, `sent` el propio, `status` e `info` de Paxon. `next` es el lugar
que sigue; dado como `after`, la siguiente llamada entrega solo lo nuevo.

| Parámetro | Significado |
|---|---|
| `wait` | esperar texto tantos segundos; sin `wait`, la respuesta llega enseguida |
| `until` | listo en cuanto se recibe este texto, por ejemplo el prompt |
| `quiet` | listo cuando, tras recibir texto, no llega nada más durante tantos segundos; 5 sin `until` |

`ended` da el motivo del final: `until`, `quiet`, `time`, `disconnected`, o `lines` si hay más texto del pedido con `lines`. En canales de radio
lentos o muy ocupados, `until` es más fiable que `quiet`.

## Archivos {#files}

`--files CARPETA` abre una carpeta. `send_file` envía solo archivos de esa carpeta, con AutoBIN o el protocolo indicado en `protocol`.
`received_file` muestra los archivos recibidos y copia en la carpeta el indicado en `name`; los archivos que ya existen no se sobrescriben.

## Core en otro ordenador {#remote}

1. [Autoriza el ordenador](page:manage-access), mejor con un nombre propio para el script o el agente, y guarda la línea de acceso
   `paxon://connect?…` en un archivo que solo tú puedas leer.
2. Inicia `paxon-core --api --access ARCHIVO`; para un agente, con `--mcp`.

Allí el acceso se puede revocar por separado en cualquier momento.

## Seguridad {#safety}

- El texto recibido puede contener instrucciones dirigidas a un agente. Paxon lo marca como ajeno; que el agente las siga depende de él.
- Un agente suele transmitir a su proveedor lo que lee, también las notas de la base de datos de estaciones y las tramas escuchadas.
- La configuración, las contraseñas y las claves de Paxon quedan fuera del alcance de la interfaz. PaxNet, en cambio, se puede modificar en su
  prompt.

## Solución de problemas {#trouble}

`no core runs`
:   Inicia Paxon o el [servicio](page:server). En Linux, solo los miembros del grupo `paxon` llegan al core del servicio del sistema.

`which port?`
:   Hay varios dispositivos listos. Indica `port`.

`the text of the channel has started over`
:   Se ha borrado el texto del canal. Lee sin `after`.

El agente no muestra herramientas
:   Comprueba la ruta en `command`. `paxon-core --api` en el terminal muestra si se llega al core.
