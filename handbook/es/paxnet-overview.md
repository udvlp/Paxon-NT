PaxNet es el nodo de Paxon. Une varios canales de radio y enlaces IP: las estaciones se conectan a él, indican su destino en el prompt y pasan
a través de él hasta allí. Con los nodos vecinos intercambia destinos por FlexNet y NET/ROM.

Para el uso como terminal no hace falta PaxNet. Está desactivado hasta que lo configures.

![Usuarios, vecinos y el terminal propio en PaxNet](drawing:paxnet)

## Funciones {#functions}

| Ámbito | Funciones |
|---|---|
| Usuarios | prompt con los comandos de FlexNet, conexiones por todos los canales, búsqueda de estaciones, convers |
| Tránsito | conexiones a través del nodo, con una conexión propia en cada tramo; las tramas UI se repiten |
| FlexNet | medición de tiempos de enlace, destinos, búsqueda de rutas, compresión de cabeceras, los vecinos se encuentran por sí mismos |
| NET/ROM | `NODES`, circuitos, INP3 |
| Canal de radio | maestro DAMA, varios canales en un mismo transmisor |
| Operación | balizas, lista de bloqueo, mantenimiento por radio a cargo del sysop, reinicio breve sin perder las conexiones |

No incluye router IP. Una BBS existente se puede [conectar](page:paxnet-local).

::: since 4.0.4069
PaxNet tiene además una [BBS propia](page:paxnet-mailbox) para mensajes en el nodo, sin store and forward.
:::

## Canales {#channels}

PaxNet trabaja con todos los dispositivos en los que el propio Paxon lleva la capa 2: AXUDP, AXIP, IPKISS, 6PACK, KISS serie y sobre TCP,
SRP, módems AATiS, TNC7multi, PR430, AGWPE y soundmodem. Los TNC en modo host y `PC/FlexNet` llevan la capa 2 en el dispositivo y no sirven
para enlaces con vecinos.

::: since 4.0.4066
Como [acceso](page:paxnet-ports#access) para los usuarios, PaxNet utiliza también los TNC en modo host y `PC/FlexNet`.
:::

## Software probado {#tested}

| Software | Probado |
|---|---|
| (X)NET 1.39 | FlexNet, NET/ROM, INP3, convers, como esclavo del maestro DAMA |
| LinBPQ 6.0.26 | NET/ROM, INP3; FlexNet con la extensión FlexNet |
| FlexNet32 3.3g | FlexNet por AXUDP |
| conversd-saupp 1.70a | convers por TCP |

## Modo de funcionamiento {#mode}

El nodo funciona en el core, uno por core. Con PaxNet activado, el core sigue funcionando tras la última ventana, hasta que cierres la sesión
en el ordenador. Para el uso permanente conviene el [servicio](page:without-window#system-service), también en un
[ordenador sin escritorio](page:paxnet-headless).

## Autorización {#licence}

Un nodo en radio es una estación de funcionamiento automático. Según el país, necesita un indicativo propio o una autorización especial, en
Alemania de la Bundesnetzagentur. Acláralo antes de que PaxNet transmita en un canal de radio. Para conocerlo basta un enlace AXUDP.

## Páginas de esta parte {#pages}

| Tarea | Página |
|---|---|
| Poner en marcha el nodo | [Configurar PaxNet](page:paxnet-setup) |
| Usar el nodo | [Comandos en el prompt](page:paxnet-visitor), [Convers](page:convers) |
| Enlazarlo con otros nodos | [Vecinos](page:paxnet-neighbours), [Socios de convers](page:convers-partners) |
| Ajustar los canales de radio | [Canales y números de puerto](page:paxnet-ports) |
| Operar una BBS | [BBS integrada](page:paxnet-mailbox) |
| Conectar una BBS | [BBS en el nodo](page:paxnet-local) |
| Mantenerlo por radio | [Sysop](page:paxnet-sysop) |
| Supervisar, bloquear, enviar balizas | [Operación](page:paxnet-operation) |
