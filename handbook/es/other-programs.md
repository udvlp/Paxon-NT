Un TNC o una tarjeta de sonido solo los puede abrir un programa a la vez. Por eso Paxon pone sus canales de radio a disposición de otros
programas mediante un servidor KISS y otro AGWPE, por ejemplo para un mapa APRS.

::: since 4.0.4071
Los scripts y agentes de IA tienen una interfaz propia, véase [Scripts y agentes de IA](page:scripts).
:::

## Activar {#switch-on}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Accesible desde otros ordenadores**.
2. Activa en la página **Servidor KISS** la opción **Activar el servidor KISS**.
3. Haz clic en **Aplicar**. Debajo aparece la dirección del servidor.
4. Elige en el otro programa *KISS sobre TCP* (también *TCPKISS* o *Network KISS*) con la dirección `127.0.0.1` y el puerto `8001`.

![La página «Servidor KISS» con un programa conectado](scene:kiss-server)

La página muestra los programas conectados. Las tramas que transmiten aparecen en el [monitor](page:monitor).

## KISS o AGWPE {#which}

| Página | Uso |
|---|---|
| **Servidor KISS** | programas que manejan un TNC KISS por TCP; la capa 2 está en el programa |
| **Servidor AGWPE** | programas para AGW Packet Engine; además, conexiones por la capa 2 de Paxon y datos del monitor |

Los dos servidores pueden funcionar a la vez. Lo habitual es el puerto 8001 para KISS y el 8000 para AGWPE. Para APRS sirven ambos.

::: since 4.0.4065
Si un programa transmite por KISS con ACKMODE, Paxon confirma cada trama en cuanto se ha transmitido.
:::

## Conexiones {#connections}

A través del servidor AGWPE, un programa puede establecer conexiones y aceptarlas con el indicativo que registra. Asígnale un SSID que
Paxon no use: las conexiones a indicativos propios de Paxon van siempre a Paxon. Si dos programas registran el mismo indicativo, lo
recibe el primero.

Estas conexiones no ocupan ningún canal en Paxon. La página **Servidor AGWPE** las muestra junto al programa correspondiente. Si el
programa termina, Paxon corta sus conexiones.

Los programas con capa 2 propia también pueden mantener conexiones por KISS, pero no a través de TNC en modo host ni de FlexNet.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Solo programas en este ordenador** | acceso solo local |
| **También programas de la red local** | acceso desde otros ordenadores por la dirección de este |
| **Solo estas direcciones** | limita el acceso a direcciones o redes, separadas por comas, por ejemplo `192.168.1.0/24`; vacío: todas |
| **Canal** | un canal de radio o **Todos los canales**; en este caso el programa elige por el número de puerto, y la lista de abajo muestra la asignación |
| **Los programas también reciben lo que transmiten Paxon y los otros** | sin marcar, solo reciben las tramas recibidas |

::: warning
KISS y AGWPE no tienen una autenticación eficaz. Quien llegue al puerto puede transmitir con tus equipos de radio. Ábrelo solo en redes de
confianza, a ser posible solo para determinadas direcciones, y no lo redirijas desde Internet.
:::

## Solución de problemas {#trouble}

«Aún no funciona»
:   El puerto está ocupado, a menudo por Dire Wolf en el 8001. Elige otro, también en el programa.

«Un dispositivo de Paxon ya se conecta al puerto 8001 de este ordenador»
:   Dire Wolf está configurado como [dispositivo](page:devices) y escucha él mismo en ese puerto. Elige otro para el servidor, por ejemplo
    8002.

El programa no recibe nada
:   Comprueba que la página lo muestre como conectado y compara el número de puerto. Algunos programas cuentan desde 0 y otros desde 1.

El programa no transmite
:   El canal de radio tiene que estar listo en Paxon. Si la trama aparece en el monitor, Paxon la ha transmitido.

El programa no establece ninguna conexión
:   Las conexiones por la capa 2 de Paxon exigen el **Servidor AGWPE**. Comprueba el número de puerto y, en el monitor, si se transmite
    `SABM` y si tiene respuesta.

No se puede conectar con el programa
:   Tiene que registrar su indicativo, y este no debe estar introducido en Paxon.

A través de un TNC en modo host o de FlexNet, el programa solo recibe
:   Estos dispositivos solo admiten tramas UI con texto, como en APRS, y conexiones a través del **Servidor AGWPE**.

Falta un canal de radio en la lista
:   Los canales de radio de TNC en modo host y de FlexNet solo aparecen con el dispositivo en marcha.
