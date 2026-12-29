::: since 4.0.4068
Un módem PACTOR de SCS lleva Paxon a la onda corta: PACTOR y packet son dos canales de radio de un mismo dispositivo. Paxon reconoce por sí
mismo el tipo del módem y accede a él por el puerto serie, USB o la red.
:::

## Dispositivos adecuados {#hardware}

| Dispositivo | Canales de radio |
|---|---|
| DR-9400 | `DR-9400 Packet` y `DR-9400 PACTOR`; también por la red |
| DR-7000, DR-7400, DR-7800 | un puerto packet y un puerto PACTOR |
| PTC-II, PTC-IIpro, PTC-IIe, PTC-IIex, PTC-IIusb | PACTOR y los puertos packet de los módems integrados |

Los datos se basan en la documentación del fabricante; los módems DR aún no se han probado con Paxon NT. Tracker y DSP TNC no tienen PACTOR;
úsalos con [KISS](page:kiss) o en [modo host](page:hostmode).

## Requisitos {#needs}

- módem con modo host WA8DED en el firmware, como lo entrega SCS,
- puerto serie, USB o, con el DR-9400, una conexión de red,
- la velocidad a la que está ajustado el módem.

## Configurar {#setup}

![Las propiedades de un módem PACTOR](scene:pactor)

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `SCS PACTOR/PR`.
2. En **Puerto**, elige el [puerto serie](page:devices#serial-ports) o escribe la dirección del DR-9400 con el puerto 3000, por ejemplo
   `pxdragon-lan:3000`, por wifi `pxdragon-wlan:3000`.
3. Con una conexión serie, elige la **Velocidad (baudios)**; por defecto son 38400 baudios.
4. Haz clic en **OK** y después en **Aplicar**.

Cuando el módem está **Listo**, el diálogo muestra sus canales de radio con el tipo reconocido. Un módem ya configurado como `Hostmode` sigue
funcionando sin cambios; también al pasar a `SCS PACTOR/PR` se conservan los identificadores de sus canales de radio.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Modulación (packet)** | `R300` y `R600` son Robust Packet en onda corta, `1200` AFSK, `9600` FSK; **sin cambios** deja el ajuste del módem |
| **TXDELAY (packet, ms)** | retardo tras activar el transmisor, hasta 30000 ms; 0 deja el ajuste del módem |
| **Mostrar las conexiones PACTOR de otras estaciones** | modo Listen en el canal PACTOR |
| **Inicialización**, **Desinicialización** | más comandos del modo host, véase [TNC en modo host](page:hostmode#init) |

Paxon ajusta la modulación y TXDELAY solo en los módems DR. En el PTC-II, los comandos correspondientes van en la **Inicialización**. También
allí el DR-9400 espera los tiempos en milisegundos.

## Conectar {#connect}

En el diálogo **Conectar**, elige el canal de radio para PACTOR o para packet. Durante una conexión PACTOR, dos comandos controlan el sentido de
la transmisión:

| Comando | Tecla | Efecto |
|---|---|---|
| **Conexión › Pactor › ChangeOver** | `Ctrl+Y` | cede la transmisión en cuanto se ha enviado todo |
| **Conexión › Pactor › BreakIn** | `Ctrl+B` | toma la transmisión de la otra estación |

## Solución de problemas {#trouble}

«El TNC no responde»
:   Comprueba la alimentación, el cable y la **Velocidad (baudios)**, en la red la dirección y el puerto. Ningún otro programa debe ocupar el
    módem.

Otro programa ya no reconoce el módem DR
:   Al abrirlo, Paxon desactiva la compatibilidad con PTC-II (`PTCC 0`) para que el módem indique su tipo; programas como AirMail la
    necesitan. No se guarda: apaga y enciende el módem, o escribe `PTCC 1` en modo terminal.

No se establece ninguna conexión en PACTOR
:   Comprueba la frecuencia, la banda lateral y el nivel de audio en el transceptor; Paxon no los ajusta.
