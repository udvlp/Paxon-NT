En Paxon, un *dispositivo* es un acceso a un canal de radio o a una estación remota en la red: tarjeta de sonido, TNC, radiomódem, otro
programa o un trayecto IP. Cada tipo de dispositivo tiene su propia página con requisitos, hardware adecuado y parámetros.

## Configuraciones habituales {#easy}

*Transceptor sin TNC*
:   [Soundmodem](page:soundmodem). Con transceptores que llevan tarjeta de sonido USB basta el cable USB; si no, hace falta una interfaz
    con control de PTT.

*TNC existente*
:   [6PACK](page:sixpack), si hay firmware para ello; si no, [KISS](page:kiss). La capa 2 funciona entonces en Paxon.

*Sin digipeater al alcance por radio*
:   [AXUDP](page:axudp) por Internet o HAMNET. El operador del digipeater tiene que configurar el enlace en su lado.

## Hardware y tipo de dispositivo {#have}

El tipo de dispositivo se elige en **Herramientas › Configuración › Dispositivos** con **Añadir**.

::: since 4.0.4070
El diálogo describe, para cada tipo de dispositivo, a qué hardware o programas está destinado y qué requiere.
:::

| Hardware o extremo remoto | Tipo de dispositivo |
|---|---|
| Transceptor con tarjeta de sonido USB o interfaz para tarjeta de sonido | `Soundmodem`, véase [Soundmodem](page:soundmodem) |
| TNC con 6PACK, suelto o en anillo | `6PACK`, véase [6PACK](page:sixpack) |
| TNC2, TNC3, NinoTNC, Mobilinkd y otros TNC con KISS | `KISS serie`, véase [TNC KISS](page:kiss) |
| Kenwood TH-D72, TH-D74, TH-D75, TM-D710, TS-2000 | `KISS serie`, véase [Kenwood](page:kiss#kenwood) |
| Digipeater por Internet o HAMNET | `AXUDP`, véase [AXUDP](page:axudp) |
| Usuarios desde cualquier dirección, en tu propio digipeater | `AXUDP acceso de usuarios`, véase [AXUDP acceso de usuarios](page:axudp-users) |
| TNC2 o TNC3 con modo host WA8DED | `Hostmode`, véase [TNC en modo host](page:hostmode) |
| Módem PACTOR de SCS: DR-9400, DR-7x00, PTC-II | `SCS PACTOR/PR`, véase [PACTOR con módems SCS](page:pactor) |
| Módem USB AS296 o AS607 de AATiS | `AATiS`, véase [Módems AATiS](page:aatis) |
| PR430, Quansheng UV-K5 V3 con Paxon-Modem | `PR430`, véase [PR430 y UV-K5 V3](page:pr430) |
| TNC7multi en la posición para FlexNet | `TNC7multi`, véase [TNC7multi](page:tnc7multi) |
| Dire Wolf y otros programas con KISS sobre TCP | `KISS sobre TCP`, véase [KISS sobre TCP](page:direwolf) |
| Programas con interfaz AGWPE | `AGWPE`, véase [AGWPE](page:agwpe) |
| FlexNet32 en Windows | `PC/FlexNet`, véase [PC/FlexNet](page:flexnet) |
| Extremo remoto que solo admite AXIP | `AXIP`, véase [AXIP](page:axip) |
| Anillo de TNC con TRKISS | `SRP`, véase [Anillo SRP](page:srp) |
| TNC4e en la red | `IPKISS`, véase [IPKISS](page:ipkiss) |

Si un TNC admite varios modos, es preferible 6PACK a KISS, y KISS al modo host. Con 6PACK, el TNC comunica la DCD y el estado de
transmisión en tiempo real. Solo con 6PACK y KISS están disponibles todos los parámetros AX.25, AX.25 2.2 y la información completa en el
monitor y el inspector de enlace.

## Varios dispositivos {#several}

Pueden funcionar hasta 32 dispositivos a la vez. El canal de radio se elige al conectar. Qué pueden compartir varios dispositivos se
explica en [Gestionar dispositivos](page:devices#several).
