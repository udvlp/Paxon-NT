El monitor muestra todas las tramas AX.25 transmitidas y recibidas en los canales de radio. Está siempre en la parte inferior de la
ventana; `F12` o **Monitor** en la barra de canales lo muestra a tamaño completo.

![El monitor y, debajo, las estaciones escuchadas](scene:monitor)

## Estructura de una línea {#line}

```
[000: DL2ABC-7 > DB0ABC v DB0XYZ* I21^]
list paxon
```

| Parte | Significado |
|---|---|
| `000` | canal de radio: `0` es el número del [dispositivo](page:devices#order); `00`, su puerto |
| `DL2ABC-7 > DB0ABC` | origen y destino |
| `v DB0XYZ*` | ruta de digipeaters; `*` marca los que ya han repetido la trama (bit H) |
| `I21` | tipo de trama con N(R) y N(S), aquí N(R) = 2 y N(S) = 1; en `RR`, `RNR`, `REJ` y `SREJ`, solo N(R) |
| `^` | command/response y poll/final, véase abajo |

| Carácter | C/R | P/F |
|---|---|---|
| `^` | command | 0 |
| `+` | command | 1 (poll) |
| `v` | response | 0 |
| `-` | response | 1 (final) |

El contenido aparece en verde debajo de la cabecera. Las tramas recibidas son azules; las transmitidas, rojas.

## Tipos de trama {#types}

| Tipo | Función |
|---|---|
| `SABM`, `SABME` | establecimiento de la conexión con módulo 8 (AX.25 2.0) o módulo 128 (AX.25 2.2) |
| `UA` | confirmación de `SABM`, `SABME` y `DISC` |
| `DM` | conexión rechazada, o no existe ninguna conexión |
| `DISC` | desconexión |
| `I` | trama de información, numerada y sujeta a confirmación |
| `RR` | listo para recibir, confirma todas las tramas hasta N(R) - 1 |
| `RNR` | como `RR`, pero no listo para recibir |
| `REJ` | vuelve a pedir todas las tramas desde N(R) |
| `SREJ` | vuelve a pedir solo la trama N(R) (AX.25 2.2) |
| `FRMR` | error de protocolo |
| `XID`, `TEST` | negociación de parámetros, prueba del trayecto |
| `UI` | datagrama sin conexión ni confirmación: balizas, APRS |

`REJ` frecuentes y tramas I transmitidas varias veces con el mismo N(S) apuntan a errores de transmisión o colisiones. Si un `SABM` queda
sin respuesta, la estación remota no te recibe o tú no recibes su respuesta.

Las tramas con una capa 3 distinta de texto llevan una indicación al final, por ejemplo `NET/ROM`, `FLEXNET` o `IP`. Lo que se comunican
entre sí los nodos NET/ROM y FlexNet se muestra en forma legible; las [tramas APRS](page:beacon-aprs#others), decodificadas.

## Filtros {#filter}

En **Herramientas › Configuración › Monitor** se pueden ocultar tipos de trama y contenidos, por ejemplo con **Estado** todas las tramas
sin datos útiles. La vista previa de al lado muestra el efecto.

**Solo indicativos**
:   Tramas de estos indicativos o dirigidas a ellos, separados por espacios. `DG1*` representa todos los indicativos que empiezan así;
    sin SSID se incluyen todos los SSID.

**Solo canal**
:   Tramas de un canal de radio. **Todos los canales** anula la restricción.

Un filtro activo figura en la barra de estado del monitor.

## Grabación {#record}

**Archivo › Grabar el monitor** escribe todas las tramas, sin filtrar y con marca de tiempo, en un archivo (pcapng) para
[Wireshark](https://www.wireshark.org/). El mismo comando termina la grabación.

El texto mostrado lo guarda **Archivo › Guardar** con el monitor seleccionado.

::: warning
Las grabaciones contienen también el tráfico de otras estaciones. Pásalas solo a quien corresponda, por ejemplo a un sysop para buscar un
fallo.
:::
