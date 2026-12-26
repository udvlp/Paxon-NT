AXUDP lleva tramas AX.25 en datagramas UDP por Internet o HAMNET. Cada dispositivo forma un enlace con una estación remota, por lo general
un digipeater.

## Estaciones remotas adecuadas {#hardware}

| Software de la estación remota | Nota |
|---|---|
| (X)NET | probado con 1.39 |
| LinBPQ y BPQ32 | probado; el operador lo configura con `MAP` |
| FlexNet32 | probado, con el controlador AXUDP |
| `ax25ipd` en Linux | |
| Paxon NT y Paxon 3 | enlace directo entre dos terminales |

## Requisitos {#needs}

El operador de la estación remota tiene que configurar el enlace en su lado. Hay que intercambiar:

| Datos de la estación remota | Tus datos |
|---|---|
| dirección, por ejemplo `axudp.example.org` | indicativo con SSID |
| puerto UDP, normalmente 10093 | puerto UDP, si lo piden |
| | dirección fija o nombre DNS dinámico, si lo piden |

Muchos digipeaters aprenden por sí mismos la dirección de origen; entonces no hace falta dar la tuya.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `AXUDP`.
2. Introduce en **Estación remota (dirección o nombre)** la dirección y el puerto.
3. El puerto local sigue siendo 10093 si no se ha acordado otra cosa.
4. Pon como nombre el indicativo del digipeater; aparece en el diálogo **Conectar**.
5. Haz clic en **OK** y después en **Aplicar**.

![Las propiedades de un dispositivo AXUDP](scene:axudp)

## Router y cortafuegos {#router}

Paxon envía cada 25 segundos un datagrama vacío para que se mantenga la asignación NAT del router. Para conexiones salientes, por lo
general basta con eso.

![Dos ordenadores detrás de routers y dónde va cada dirección](drawing:axudp)

Si la estación remota debe poder conectar contigo en cualquier momento, hace falta en el router una redirección del puerto UDP 10093 al
ordenador y, además, permitirlo en el cortafuegos de este.

## Varias estaciones remotas {#several}

Cada estación remota tiene su propio dispositivo. Todos pueden usar el mismo puerto local; se distinguen por la dirección de origen.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Puerto UDP remoto** | puerto de destino |
| **Puerto UDP local** | puerto de recepción, que la estación remota debe poner como puerto de destino; por debajo de 1024 (por ejemplo 93), en Linux hace falta un [permiso](page:ipkiss#rights) |
| **Intervalo de keepalive en segundos (0 = no)** | intervalo de los datagramas vacíos que mantienen abierta la asignación NAT |

## Solución de problemas {#trouble}

**Listo**, pero no hay respuesta
:   El estado solo indica que el socket está abierto. Si el monitor muestra únicamente tramas transmitidas, falta la entrada en la
    estación remota o allí no son correctos la dirección y el puerto.

«No se ha encontrado la dirección …»
:   El nombre no se puede resolver: comprueba la grafía o el acceso a la red.

«Otro dispositivo ya tiene la estación remota …»
:   Dos dispositivos tienen la misma estación remota y el mismo puerto local.

«Datagramas descartados por suma de comprobación (FCS) errónea»
:   Llegan al puerto datos que no son AXUDP. Si es algo aislado, no tiene importancia.

::: warning
AXUDP no tiene autenticación. Paxon solo acepta datagramas de la dirección configurada, pero las direcciones de origen se pueden
falsificar.
:::
