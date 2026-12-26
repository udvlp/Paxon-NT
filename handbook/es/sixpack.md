6PACK transmite, además de las tramas, la DCD y el estado de transmisión del TNC en tiempo real. Por eso el acceso al canal lo controla
Paxon, y en un puerto serie pueden funcionar hasta siete TNC en anillo. Paxon se comporta como el controlador `6pack.dll` de FlexNet.

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, por ejemplo TNC2C y TNC2H | con la EPROM `6pack.bin` del grupo FlexNet |
| TNC3S | con firmware 6PACK; los dos módems son dos dispositivos en Paxon. Probado de esta forma. |
| Quansheng UV-K5 V3 | con firmware 6PACK; con [`PR430`](page:pr430#uv-k5), Paxon controla además la frecuencia |

Para el PR430 hay un [tipo de dispositivo propio](page:pr430).

## Requisitos {#needs}

- uno o varios TNC con firmware 6PACK,
- puerto serie o adaptador USB,
- la misma velocidad en todos los TNC.

Un solo TNC se conecta como siempre. En el *anillo*, TXD del ordenador va a RXD del primer TNC, el TXD de este al siguiente y el último
vuelve al ordenador; los detalles están en el manual de los TNC.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `6PACK`.
2. Elige **Puerto serie** y **Velocidad**.
3. Introduce el **Número de TNC**: 0 para el primer TNC o el único.
4. Haz clic en **OK**.
5. Por cada TNC adicional, añade un dispositivo con el mismo puerto serie, la misma velocidad y el número siguiente.
6. Haz clic en **Aplicar**.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Número de TNC** | posición en el anillo, de 0 a 6 |
| **TXDELAY** | tiempo tras activar el transmisor, en unidades de 10 ms; 25 son 250 ms |
| **Persistencia**, **Slottime** | acceso al canal por p-persistencia, lo habitual es 63 y 10 (100 ms) |
| **Dúplex completo** | transmite sin tener en cuenta la DCD; solo con frecuencias de transmisión y recepción separadas |

## Calibrar {#calibrate}

**Calibrar**, en **Herramientas › Configuración › Dispositivos**, hace que el TNC transmita una señal de prueba para ajustar la
desviación: cuatro transmisiones de unos 15 segundos cada una en un minuto, que terminan antes con **Detener**.

::: tip
Usa para ello una carga artificial o una frecuencia libre.
:::

## Comprobar {#check}

A diferencia de KISS, los TNC responden durante la inicialización. Por eso, el estado **Listo** confirma también que el TNC contesta.

## Solución de problemas {#trouble}

«El TNC no responde»
:   Comprueba la alimentación, el cableado, la velocidad y el firmware. En el anillo, un solo TNC averiado interrumpe la comunicación con
    todos.

«… ocupado por otro dispositivo con otros ajustes»
:   Los dispositivos del mismo puerto serie tienen velocidades distintas o diferente handshake RTS/CTS.

La recepción funciona, el transmisor no se activa
:   El TNC indica DCD permanentemente. En módems con detección de portadora simple, el squelch debe estar cerrado.
