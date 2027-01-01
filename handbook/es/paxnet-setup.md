Esta página configura un nodo con un canal para usuarios. Los vecinos y las demás funciones siguen en las páginas siguientes.

## Requisitos {#needs}

- Al menos un [dispositivo adecuado](page:paxnet-overview#channels), configurado y en funcionamiento.
- Un indicativo para el nodo. Los indicativos con SSID que figuran como propios en **Herramientas › Configuración** se los queda el
  terminal; PaxNet no los acepta.

## Activar {#switch-on}

1. Elige **Herramientas › PaxNet**.
2. Introduce el indicativo en **Indicativo (sin SSID)**, por ejemplo `DB0XYZ`.
3. Fija con **SSID de** y **a** el rango al que atiende el nodo. Se identifica con el primer SSID.
4. Marca **Activar PaxNet**.
5. Comprueba en **Canales** en qué canales trabaja PaxNet y si allí está marcado **Los usuarios pueden conectar**.
6. Haz clic en **OK**.

![PaxNet con indicativo, rango de SSID y contraseña de sysop](scene:paxnet)

El diálogo muestra el estado «Listo - DB0XYZ» en cuanto el nodo está en marcha.

::: tip
Prevé un rango amplio de SSID. El [convers](page:convers-partners#call) ocupa un segundo SSID con los vecinos directos, y una
[BBS](page:paxnet-local) puede recibir otro. FlexNet anuncia todo el rango como un solo destino.
:::

## Comprobar {#test}

PaxNet aparece en el diálogo **Conectar** como un canal propio, «PaxNet».

1. Elige **Conexión › Conectar**, el canal «PaxNet» y como estación el indicativo del nodo.
2. En el prompt `=>`, `PARMS` muestra los puertos con sus contadores y `HELP`, los comandos.
3. Comprueba la conexión desde fuera, por radio o desde una segunda estación.

En este canal eres [sysop](page:paxnet-sysop#local) sin contraseña. También lleva a través del nodo: como estación se puede indicar cualquier
destino que PaxNet conozca.

## Saludo y textos {#texts}

La página **Textos** contiene:

| Campo | Uso |
|---|---|
| **Saludo** | va tras «PaxNet» y la versión en la primera línea |
| **Respuesta a INFO** | ubicación, frecuencias, operador |
| **Respuesta a AKTUELL** | novedades |
| **Respuesta a HELP** | vacío: lista de comandos |

El saludo debe ser breve; se transmite en cada conexión. Los campos solo dividen las líneas largas en la pantalla; los finales de línea y las
líneas vacías se transmiten tal como se han introducido.

## Comandos propios {#commands}

::: since 4.0.4060
La página **Comandos** contiene comandos del prompt que conectan con una estación determinada, por ejemplo la BBS o el DX-Cluster, uno por
línea, `nombre [puerto:]indicativo [digipeaters]`:

| Línea | Efecto |
|---|---|
| `DX DB0ABC-6` | `DX` conecta como `C DB0ABC-6` |
| `M -8` | `M` conecta como `C -8` con el SSID 8 del nodo, véase [BBS](page:paxnet-local#own-ssid) |
| `BOX 2:DB0MBX-8 DB0DIG` | en el puerto 2 a través del digipeater DB0DIG |

- El nombre tiene como máximo 12 letras y cifras y se puede abreviar.
- Va antes que las abreviaturas de los comandos integrados: si `M` lleva a otra BBS, la integrada sigue disponible como `MA`.
- No valen los comandos integrados completos ni `C`, `H`, `Q` y `SY`.
- `HELP` enumera los comandos propios mientras **Respuesta a HELP** esté vacío.
- Por radio, el sysop los edita con `READ M` y `WRITE M`.
:::

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **SSID de**, **a** | SSID del nodo, de 0 a 15 |
| **Desconectar tras** | minutos sin tráfico hasta desconectar a un usuario, por defecto 0 = nunca |
| **Conexiones por estación** | conexiones simultáneas de una estación, por defecto 16, 0 = sin límite |
| **Contraseña de sysop** | al menos 20 caracteres, véase [Sysop](page:paxnet-sysop#password) |

## Solución de problemas {#trouble}

«No se ha indicado un indicativo propio para PaxNet»
:   El campo **Indicativo (sin SSID)** está vacío o no contiene un indicativo válido.

Las estaciones no reciben respuesta al conectar
:   El nodo solo atiende a los SSID del rango. Comprueba también el estado del dispositivo y el [monitor](page:monitor).

Las estaciones reciben un `DM`
:   En el canal falta **Los usuarios pueden conectar**, la estación está en la [lista de bloqueo](page:paxnet-operation#blocked) o ha
    alcanzado el número de conexiones permitido.

En lugar del prompt responde el terminal
:   El indicativo con ese SSID figura también entre los indicativos propios de Paxon.
