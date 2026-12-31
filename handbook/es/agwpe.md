Mediante el protocolo TCP de AGW Packet Engine, Paxon usa los canales de radio de otros programas. Se intercambian tramas AX.25
completas; la capa 2 funciona en Paxon.

## Programas adecuados {#hardware}

| Programa | Puerto TCP |
|---|---|
| AGW Packet Engine y Packet Engine Pro | 8000 |
| SoundModem de UZ7HO | 8000, hay que activarlo en sus ajustes |
| Dire Wolf | 8000; es preferible el tipo de dispositivo [KISS sobre TCP](page:direwolf) |

Si un programa ofrece también KISS sobre TCP, es preferible [KISS](page:direwolf#hardware).

Este tipo de dispositivo aún no se ha probado con un servidor AGWPE real; los comentarios son bienvenidos.

## Requisitos {#needs}

- un programa configurado con servidor AGWPE,
- su dirección y su puerto TCP.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `AGWPE`.
2. Introduce **Host** y **Puerto TCP**; `localhost` es tu propio ordenador.
3. Elige en **Puerto de radio del servidor** el canal de radio, empezando por 1.
4. Haz clic en **OK** y después en **Aplicar**.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Puerto de radio del servidor** | canal de radio en el otro programa; un dispositivo por canal |
| **Usuario**, **Contraseña** | solo si el servidor pide identificarse |

TXDELAY y el acceso al canal se ajustan en el otro programa.

::: warning
El usuario y la contraseña se transmiten sin cifrar. Úsalos solo en redes de confianza y no para otros accesos.
:::

## Solución de problemas {#trouble}

«El servidor no responde (comprobar usuario y contraseña)»
:   Falta la identificación o se ha rechazado.

«El servidor no tiene ningún puerto de radio …»
:   El **Puerto de radio del servidor** es mayor que el número de sus canales.

«No es un servidor AGWPE (comprobar el puerto TCP)»
:   En ese puerto responde otro programa, a menudo el servidor KISS en el 8001.

El dispositivo no llega a estar listo
:   Paxon lo vuelve a intentar cada 5 segundos y el estado indica el motivo. Comprueba que el programa esté en marcha y que su servidor
    AGWPE esté activado. En otro ordenador, el cortafuegos tiene que permitir el puerto.
