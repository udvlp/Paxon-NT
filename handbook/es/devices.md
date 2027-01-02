Un *dispositivo* conecta un canal de radio o una estación remota de la red. Esta página describe lo que vale para todos los tipos; cómo
elegir uno se explica en [Elegir el dispositivo](page:choose-device).

![La lista de dispositivos: dos están listos y uno tiene un error](scene:devices)

## Añadir dispositivos {#add}

1. Elige **Herramientas › Configuración › Dispositivos** y haz clic en **Añadir** (el signo más).
2. Elige el tipo de dispositivo.
3. Ajusta las propiedades y confirma con **OK**.
4. Haz clic en **Aplicar**. Solo entonces abre Paxon el dispositivo; el resultado aparece en la columna **Estado**.

**Propiedades** vuelve a abrir los ajustes. Sin su marca, un dispositivo sigue en la lista, pero está desactivado.

::: since 4.0.4074
TXDELAY, persistencia, slottime, dúplex completo y los parámetros de la página **AX.25** valen desde **Aplicar**; las conexiones existentes se
conservan. En el soundmodem esto vale también para el **Nivel de transmisión** y el realce de 2200 Hz. Un módem AATiS y un TNC con IPKISS se
abren de nuevo para TXDELAY, persistencia y slottime, y sus conexiones terminan.

Ningún dispositivo tiene ya un campo para TXTAIL; la espera tras la última trama es siempre 0. Un TNC sabe por sí mismo cuándo ha salido el
último bit; el soundmodem suelta el PTT en cuanto la tarjeta de sonido lo ha reproducido todo.
:::

## Estado {#status}

| Estado | Significado |
|---|---|
| **Listo** | dispositivo abierto |
| **Error** | con indicación de la causa, véase [Solución de problemas](page:help#devices) |
| **Desactivado** | marca no puesta |
| **Inactivo** | recién añadido, aún no abierto con **Aplicar** |

El icono de antena, a la derecha de la barra de menús, resume el estado y abre esta página.

**Listo** se refiere a la conexión con el dispositivo, no al trayecto por radio. Con KISS y AXUDP, Paxon no se da cuenta de que el otro
extremo está mudo, porque ninguno de los dos protocolos prevé una respuesta.

## Comprobar {#check}

::: since 4.0.4066
**Comprobar** muestra lo que Paxon puede constatar del dispositivo elegido sin transmitir, y lo mantiene al día. Debajo de la lista figura
qué hacer con el punto elegido. El dispositivo se comprueba tal como se ajustó la última vez con **Aplicar**.

![Comprobación de un soundmodem cuya grabación está saturada](scene:port-check)

| Punto | Qué se comprueba |
|---|---|
| **Dispositivo** | si la interfaz, la tarjeta de sonido o la conexión de red está abierta |
| **TNC** | si el TNC responde; con KISS e IPKISS solo lo muestra una trama recibida |
| **Nivel** | con el soundmodem, si la última trama tenía al menos -30 dB y la grabación no está ni en silencio ni saturada |
| **Canal** | si el canal lleva ocupado sin pausa al menos 3 minutos |
| **Dañado** | con el soundmodem, la proporción de tramas dañadas, 20 % como máximo; a partir de 20 tramas |
| **Oído** | el número de estaciones en la última hora |
| **Duración** | si Maxframe tramas de 256 bytes duran 10 s como máximo, pero más que TXDELAY |

**pendiente** significa que el punto (aún) no se puede juzgar.

Los dispositivos no informan de si el PTT conmuta. Lo muestra la respuesta a un ping: escribe una estación y haz clic en **Enviar ping**.
Paxon envía entonces una trama TEST, véase [Ping](page:heard-follow#ping). Los TNC en modo host y PC/FlexNet no pueden hacerlo.
:::

## Nombre {#name}

Cada dispositivo puede recibir un **Nombre** en sus propiedades, por ejemplo «70 cm» o el indicativo del digipeater. Aparece en la lista
detrás del estado y, en el diálogo **Conectar**, en lugar del puerto serie o de la dirección; en modo host y con PC/FlexNet sigue al nombre
del canal de radio. Un nombre nuevo se aplica con **Aplicar**; las conexiones existentes se conservan.

## Orden {#order}

Los botones de flecha cambian el orden. Este determina la disposición en el diálogo **Conectar** y el número de
dispositivo en el monitor, empezando por `0`, salvo que el canal de radio tenga asignado otro [número de puerto](page:paxnet-ports#numbers).

::: since 4.0.4070
Un dispositivo también se puede arrastrar con el ratón a otro lugar de la lista. `Esc` cancela el arrastre.
:::

## Varios dispositivos {#several}

Puede haber hasta 32 dispositivos. Pueden compartir

- varios dispositivos AXUDP, un puerto UDP local, con estaciones remotas distintas,
- varios dispositivos KISS, 6PACK o SRP, un puerto serie, con números distintos, pero la misma velocidad y el mismo handshake RTS/CTS,
- varios soundmodems, una [tarjeta de sonido](page:soundmodem#shared), por ejemplo dos equipos en los canales izquierdo y derecho, o 1200
  y 9600 bit/s en uno solo.

Otros programas no pueden usar a la vez un puerto serie abierto por Paxon. Para ellos, Paxon ofrece un
[servidor KISS y otro AGWPE](page:other-programs).

::: since 4.0.4074
Si dos dispositivos oyen el mismo canal de radio, por ejemplo un soundmodem y el TNC de un walkie, solo responde uno de ellos. Una conexión se
queda en el dispositivo que la ha aceptado; el otro escucha. Si el primero deja de oír la estación remota, el otro acepta su tercera petición
de conexión. Paxon reconoce el canal común porque ambos reciben las mismas tramas; no hay nada que ajustar. Se exceptúan los dispositivos con
capa 2 propia (modo host, FlexNet), ya que responden por sí mismos.
:::

## Puertos serie {#serial-ports}

Las propiedades muestran los puertos existentes. Para encontrar un adaptador USB, compara la lista antes y después de enchufarlo.

::: since 4.0.4074
Un dispositivo que enchufes con las propiedades abiertas aparece por sí solo en la lista a los pocos segundos, también las tarjetas de sonido,
los chips de sonido para el PTT y los módems AATiS.
:::

| Sistema | Ejemplo |
|---|---|
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` |
| macOS | `/dev/cu.usbserial-1420` |
| Windows | `COM3` |

En Linux, el usuario debe pertenecer al grupo `dialout` (Arch Linux: `uucp`). El cambio vale a partir del siguiente inicio de sesión:

```
sudo usermod -aG dialout $USER
```

## Parámetros AX.25 {#ax25}

En los dispositivos cuya capa 2 funciona en Paxon, las propiedades incluyen la página **AX.25**. Los parámetros y su efecto se describen
en [AX.25 e inspector de enlace](page:ax25).

## Calibrar {#calibrate}

**Calibrar** transmite durante un minuto, o hasta **Detener**, una señal de prueba para ajustar la desviación. Está disponible con
[6PACK](page:sixpack#calibrate), SRP y PR430 mientras funciona el dispositivo. Con el soundmodem se puede elegir la
[señal de prueba](page:soundmodem#test-signals).

## Extensiones {#extensions}

::: since 4.0.4067
Una *extensión* aporta un módem adicional que no forma parte de Paxon. Es una carpeta con un programa para cada sistema operativo:

1. Crea la carpeta `extensions` en la [carpeta de los ajustes](page:reference#files) si aún no existe.
2. Copia en ella la carpeta de la extensión y vuelve a abrir **Herramientas › Configuración**.
3. La extensión aparece ahora con su nombre en **Añadir**. Sus propios ajustes están en la primera página de las propiedades.

El programa se ejecuta con los permisos de Paxon. Usa solo extensiones de origen fiable.

Una [copia de seguridad](page:backup) no contiene extensiones.
:::

## Quitar dispositivos {#remove}

**Quitar** (la cruz) borra el dispositivo seleccionado. Las conexiones que pasan por él terminan con **Aplicar**.
