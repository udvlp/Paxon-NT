En el modo host WA8DED, la capa 2 funciona en el TNC: es él quien establece conexiones, confirma y repite. Paxon solo intercambia con él
comandos y datos útiles.

## Modo host, 6PACK o KISS {#or-kiss}

| | Modo host | [6PACK](page:sixpack), [KISS](page:kiss) |
|---|---|---|
| Capa 2 | en el TNC | en Paxon |
| conexiones simultáneas | limitadas por los canales del TNC | limitadas por los canales de Paxon |
| parámetros AX.25, AX.25 2.2 | según el firmware, con sus comandos | página [**AX.25**](page:ax25) del dispositivo |
| [Inspector de enlace](page:ax25#inspector) | limitado | completo |

Es preferible 6PACK y, si no, KISS. «The Firmware» admite el modo host y KISS; 6PACK necesita un [firmware propio](page:sixpack#hardware).

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, por ejemplo TNC2C y TNC2H | con «The Firmware» o firmware WA8DED en la EPROM |
| TNC3, por ejemplo TNC3S | modo host en el firmware original |
| DR-9400, DR-7x00, PTC-II (SCS) | tipo de dispositivo propio `SCS PACTOR/PR`, véase [PACTOR con módems SCS](page:pactor) |
| SCS Tracker y DSP TNC | por USB como puerto serie |

Los datos se basan en la documentación de los fabricantes; no todos los dispositivos se han probado con Paxon NT.

No son adecuados los TNC con un modo host propio del fabricante, como Kantronics KPC-3 y KAM o AEA PK-232. Úsalos con [KISS](page:kiss).

## Requisitos {#needs}

- TNC con modo host WA8DED; el firmware TAPR del TNC2 no lo admite,
- puerto serie o adaptador USB,
- la velocidad del terminal del TNC, normalmente 9600 o 38400.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `Hostmode`.
2. Elige [**Puerto**](page:devices#serial-ports) y **Velocidad**; por defecto son 38400 baudios.
3. Haz clic en **OK** y después en **Aplicar**.

Paxon pasa el TNC al modo host y pone en sus canales los indicativos propios. El estado cambia de «Cambiando a modo host» a **Listo**.

## Inicialización {#init}

**Inicialización** contiene los comandos que se envían al abrir y **Desinicialización**, los que se envían al cerrar; un comando por línea,
sin `Esc` delante. Ejemplos para «The Firmware»:

| Línea | Significado |
|---|---|
| `T 25` | TXDELAY 250 ms |
| `P 63` | Persistencia |
| `W 10` | Slottime 100 ms |
| `O 4` | Maxframe 4 |

Paxon omite los comandos que empiezan por `C`, `D`, `I`, `M`, `Q` e `Y`, porque gestiona él mismo las conexiones, los indicativos, el
monitor y el número de canales. Las respuestas del TNC aparecen en el monitor.

## Comprobar {#check}

El [monitor](page:monitor) solo muestra lo que el TNC comunica en modo host. Según el firmware, faltan las tramas con una capa 3 distinta
de texto.

## Solución de problemas {#trouble}

«El TNC no responde»
:   Comprueba la alimentación, el cable y la velocidad; en el TNC2 se ajusta con interruptores DIP.

«Cambiando a modo host» no desaparece
:   El firmware no conoce el modo host o el TNC sigue en modo KISS. Apágalo y vuelve a encenderlo, o úsalo como dispositivo
    [KISS](page:kiss).

Se rechazan conexiones entrantes aunque haya canales libres en Paxon
:   Los canales del TNC están ocupados; el firmware antiguo suele tener solo cuatro.
