::: since 4.0.4062
En la posición para FlexNet, el TNC7multi de IfD Güttner habla un protocolo propio. Paxon lleva en él la capa 2 y el acceso al canal y ajusta
el módem del TNC, sin el controlador `TncLink.dll` y en cualquier sistema.
:::

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC7multi | AFSK a 1200 baudios y FSK a 9600 baudios, con un módem adicional hasta 115200 baudios; USB y RS232 |

Este tipo de dispositivo está hecho según el controlador del fabricante y todavía no se ha probado con el TNC; se agradecen comentarios. En
las posiciones `1k2`, `9k6` y `3` a `7`, el TNC7multi trabaja con [KISS](page:kiss) y la suma de verificación SMACK; en la posición `2`, en
[modo host](page:hostmode).

## Requisitos {#needs}

- conmutador del TNC en la posición `1`,
- cable USB o puerto serie,
- por encima de 9600 baudios, un módem adicional y TOS 1.16 o posterior.

## Configurar {#setup}

![Las propiedades de un TNC7multi](scene:tnc7multi)

1. Pon el conmutador del TNC en `1`.
2. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `TNC7multi`.
3. Elige el [**Puerto serie**](page:devices#serial-ports) y la **Velocidad (baudios)**, véase abajo.
4. Elige la **Velocidad radio (bit/s)** e introduce la **Modulación (mVpp)** que necesita tu transceptor.
5. Haz clic en **OK** y después en **Aplicar**.

| Conexión | Velocidad de fábrica |
|---|---|
| USB, TOS 1.22 | 460800 |
| USB, TOS anterior | 115200 |
| RS232 | 38400 |

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Velocidad (baudios)** | entre el ordenador y el TNC; al menos el cuádruple de la velocidad radio |
| **Velocidad radio (bit/s)** | 1200 es AFSK, 9600 FSK; las velocidades superiores requieren el módem adicional |
| **Modulación (mVpp)** | tensión de salida del módem, de 100 a 2200 mV; determina la desviación |
| **TxFIR (0-15)** | número del filtro de transmisión; el valor predeterminado es 0 |
| **TXDELAY** | tiempo tras activar el transmisor en unidades de 10 ms, 51 como máximo |
| **RxMuteD (ms)** | silencia el receptor después de transmitir; un valor mayor ayuda si el transceptor produce perturbaciones tras la conmutación |
| **Dúplex completo** | transmite sin esperar a que el canal quede libre |

Paxon transmite los ajustes al abrir el puerto y de nuevo cuando el TNC ya no los tiene tras encenderse. El LED CON se enciende al recibir y
STA al transmitir.

## Solución de problemas {#trouble}

«El TNC no responde»
:   El conmutador no está en `1` o la **Velocidad (baudios)** no es la de la conexión.

«Error» con el nombre del puerto
:   El puerto no existe, lo ocupa otro programa o, en Linux, falta el [permiso](page:devices#serial-ports).

El transceptor no transmite aunque se enciende el LED PTT
:   Comprueba la línea de PTT y reduce la modulación; con una tensión demasiado alta, algunos transceptores no transmiten.
