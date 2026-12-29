SRP (Serial Ring Protocol de DL1GJI, llamado SRPM en (X)NET) hace funcionar varios TNC, con hasta 16 puertos de radio en total, en anillo
en un solo puerto serie. El acceso al canal está en los TNC y la capa 2, en Paxon. Para un solo TNC es más
sencillo [6PACK](page:sixpack) o [KISS](page:kiss).

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC2, por ejemplo TNC2C y TNC2H | con TRKISS en la EPROM; sin modificación, 19200 baudios como máximo |
| TNC3, por ejemplo TNC3S | con TRKISS; un puerto de radio por módem |
| SCS PTC-IIpro y DR-7800 | se conmutan con una plantilla, véase abajo |

## Requisitos {#needs}

- la misma velocidad en todos los TNC,
- cableado en anillo: TXD del ordenador a RXD del primer TNC, el TXD de este al siguiente y el último de vuelta al ordenador,
- puerto serie o adaptador USB.

## Configurar {#setup}

1. Cablea los TNC en anillo según su manual.
2. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `SRP`.
3. Elige **Puerto serie** y **Velocidad**; por defecto son 19200 baudios.
4. Introduce el **Puerto del anillo**. Los puertos de radio se numeran desde 0 en el orden del anillo.
5. Por cada puerto de radio adicional, también el segundo de un TNC3, añade un dispositivo en el mismo puerto serie y haz clic en
   **Aplicar**. La velocidad y el handshake RTS/CTS son iguales para todos los dispositivos de un puerto serie.

Los TNC de SCS hay que conmutarlos antes: elige en la página **Modo KISS** la **Plantilla** y haz clic en **Insertar**, solo en uno de los
dispositivos del anillo. Paxon envía las líneas mientras el anillo no responda; el último dispositivo que se cierra vuelve a salir del
modo. Con los TNC con TRKISS no hace falta.

En cuanto los TNC las comunican, el estado indica la versión y la velocidad del módem.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Puerto del anillo** | puerto de radio en el anillo, desde 0 |
| **TXDELAY**, **Persistencia**, **Slottime**, **TXTAIL** | se transfieren al TNC para cada puerto de radio |

## Solución de problemas {#trouble}

«No hay puerto … en el anillo»
:   El número entre paréntesis indica los puertos de radio existentes. Se cuenta desde 0.

«El TNC no responde»
:   El anillo está interrumpido: comprueba la alimentación y el cableado de todos los TNC y sus velocidades.

«… ocupado por otro dispositivo con otros ajustes»
:   Los dispositivos del mismo puerto serie tienen velocidades distintas o diferente handshake RTS/CTS.
