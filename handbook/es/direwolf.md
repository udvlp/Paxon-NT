Este tipo de dispositivo conecta Paxon por KISS sobre TCP con Dire Wolf u otro módem por software, en este ordenador o en otro. La capa 2
funciona en Paxon.

::: since 4.0.4070
El tipo de dispositivo se llama `KISS sobre TCP`; hasta la versión 4.0.4069 era `Direwolf`.
:::

Para usar solo una tarjeta de sonido no hace falta Dire Wolf; para eso Paxon tiene su propio [soundmodem](page:soundmodem).

## Programas adecuados {#hardware}

| Programa | Puerto TCP |
|---|---|
| Dire Wolf | 8001 |
| SoundModem de UZ7HO | 8100, hay que activarlo en sus ajustes |
| QtSoundModem | según sus ajustes |
| `ser2net` con un TNC KISS | según su configuración |

Este tipo de dispositivo se ha desarrollado para Dire Wolf. Aún no se ha probado con los propios programas citados.

## Requisitos {#needs}

- un módem por software configurado,
- la dirección y el puerto TCP de su servidor KISS.

## Configurar {#setup}

![Las propiedades de un dispositivo para KISS sobre TCP](scene:direwolf)

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `KISS sobre TCP`.
2. Introduce en **Host** la dirección o el nombre; `localhost` es tu propio ordenador.
3. **Puerto KISS** elige el canal de radio del programa, empezando por 0.
4. Haz clic en **OK** y después en **Aplicar**.

El estado indica la versión de Dire Wolf a partir de la 1.7. Si no se puede llegar al servidor, Paxon repite el intento de conexión cada
cinco segundos.

## Iniciar Dire Wolf automáticamente {#start}

1. Activa **Iniciar Direwolf si no se ejecuta en este ordenador**.
2. Introduce en **Programa** la ruta completa si `direwolf` no está en la ruta de búsqueda.
3. Indica en **Archivo de configuración** el `direwolf.conf`.

En Windows, Dire Wolf funciona en su propia ventana de consola. Sigue funcionando después de salir de Paxon. Si se cuelga, Paxon lo
reinicia, como máximo una vez por minuto.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Enviar parámetros al TNC** | transfiere TXDELAY, Persistencia y Slottime; sin marcar, valen los de `direwolf.conf` |
| **TXDELAY** | tiempo tras activar el transmisor, en unidades de 10 ms; 30 son 300 ms |

## Solución de problemas {#trouble}

El dispositivo no llega a estar listo
:   Comprueba que el programa esté en marcha y que el puerto sea correcto; en Dire Wolf figura en `direwolf.conf` como `KISSPORT`. En otro
    ordenador, el cortafuegos tiene que permitirlo.

Dire Wolf no se inicia
:   Comprueba la ruta del programa e inicia Dire Wolf con el mismo archivo de configuración en un terminal para ver el mensaje de error.

El transmisor no se activa
:   El PTT lo controla Dire Wolf; comprueba la línea `PTT` de `direwolf.conf`.
