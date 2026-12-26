Esta página muestra un proceso completo: conectar con un digipeater, dar un comando y desconectar. En el ejemplo, `DL1ABC` llama al
digipeater `DB0XYZ`.

## Requisitos {#before}

- un indicativo propio en **Herramientas › Configuración › General**,
- un dispositivo en funcionamiento en **Herramientas › Configuración › Dispositivos**.

El icono de antena, a la derecha de la barra de menús, tiene un punto verde cuando todos los dispositivos están listos. Con un punto
rojo, la descripción emergente indica el dispositivo afectado y la causa.

## Conectar {#connect}

1. Elige un canal libre en la barra de canales.
2. Elige **Conexión › Conectar** o **Conectar** en la barra de comandos.
3. Escribe en **Estación** el indicativo: `DB0XYZ`.
4. Elige en **Indicativo propio** el indicativo y el SSID.
5. Elige en **Canales** el canal de radio.
6. Haz clic en **OK**.

![El diálogo «Conectar» con la estación DB0XYZ](scene:connect)

Paxon transmite `SABM` y la barra de estado muestra **Conectando...**. Con el `UA` de la estación remota queda establecida la conexión:

```
DL1ABC: Conectado con DB0XYZ
```

::: tip
Los digipeaters de la ruta se escriben detrás del destino: `DB0XYZ DB0ABC` llama a `DB0XYZ` a través de `DB0ABC`, véase
[Estación y ruta](page:connecting#path).
:::

## Comandos para la estación remota {#command}

Lo que escribes sale con `Intro` desde el área de entrada, debajo de la consola. El juego de comandos depende del software de la estación
remota; en la mayoría de los digipeaters, `h` da un resumen y `mh`, las últimas estaciones escuchadas.

![Conectado con DB0XYZ, el comando mh y su respuesta](scene:main-connected)

En la consola, el texto enviado aparece en rojo y el recibido en azul. Las tramas correspondientes, con confirmaciones y repeticiones, se
ven en el [monitor](page:monitor).

## Desconectar {#disconnect}

**Conexión › Desconectar** o **Desconectar** en la barra de comandos transmite `DISC`. Tras la confirmación, la consola indica:

```
DL1ABC: Desconectado de DB0XYZ
```

La mayoría de los digipeaters también desconectan con el comando `q`. El texto se conserva en la consola.

## Solución de problemas {#trouble}

«Fallo de enlace» después de mostrar mucho tiempo **Conectando...**
:   Ningún `SABM` obtuvo respuesta; por defecto son diez intentos. Comprueba la frecuencia, el desplazamiento, la velocidad, el
    indicativo con su SSID y el PTT.

El transmisor se activa, pero no llega respuesta
:   Comprueba en el monitor si llegas a decodificar la estación remota. Si es así, el fallo suele estar en la señal transmitida:
    sobremodulación, desviación insuficiente o TXDELAY demasiado corto.

«Ocupado»
:   La estación remota ha rechazado el `SABM` con `DM`, por ejemplo porque no tiene ningún canal libre o no atiende ese SSID.

En **Canales** no aparece ningún canal de radio
:   No hay ningún dispositivo listo. Un clic en el icono de antena abre la página **Dispositivos**.

Se abre **Ajustar destino UI** en lugar de **Conectar**
:   En la barra de canales está seleccionado el monitor. Cambia a un canal libre.
