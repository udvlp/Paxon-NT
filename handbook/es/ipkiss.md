IPKISS conecta un TNC4e por Ethernet. Cada puerto de radio del TNC tiene su propia dirección IP y es en Paxon un dispositivo propio. El
acceso al canal está en el TNC y la capa 2, en Paxon.

La implementación se basa en registros del tráfico y aún no se ha probado con ningún TNC real; los comentarios son bienvenidos.

## Dispositivos adecuados {#hardware}

| Dispositivo | Nota |
|---|---|
| TNC4e de DL4SAI y DL1GJI | con el programa `ipkiss`, hasta tres puertos de radio |

En cambio, los TNC serie en un adaptador de red hablan KISS sobre TCP y corresponden al tipo de dispositivo
[Direwolf](page:direwolf#hardware).

## Requisitos {#needs}

- TNC4e en la misma red,
- dirección IP de cada puerto de radio,
- este ordenador como destino en la configuración del TNC; solo ahí envía las tramas recibidas.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `IPKISS`.
2. Introduce en **Dirección del TNC** la dirección del puerto de radio.
3. Elige en **Transporte** `AXUDP` o `AXIP`, según cómo se inicie `ipkiss` en el TNC.
4. Haz clic en **OK**, añade del mismo modo los demás puertos de radio y haz clic después en **Aplicar**.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Transporte** | `AXUDP` con el puerto UDP 93 o `AXIP` |
| **Comprobar la suma de verificación** | hay que desactivarlo si el TNC funciona con `ipkiss -c` |
| **TXDELAY**, **Persistencia**, **Slottime**, **TXTAIL**, **Dúplex completo** | se transfieren al TNC para cada puerto de radio una vez por minuto y después de un reset |

## Permiso {#rights}

`AXIP` exige en todos los sistemas el permiso para raw sockets, véase [AXIP](page:axip#rights). `AXUDP` solo lo exige en Linux, porque el
puerto 93 está por debajo de 1024:

```
sudo setcap cap_net_bind_service+ep /usr/bin/paxon-core
```

La capability vale para todos los usuarios del ordenador y hay que volver a ponerla después de cada actualización. Reinicia después Paxon.
Si Paxon funciona [desde el arranque del ordenador](page:without-window#system-service), vale en su lugar el procedimiento con
`systemctl edit` como en [AXIP](page:axip#rights), con `CAP_NET_BIND_SERVICE`.

## Solución de problemas {#trouble}

**Listo**, pero no se recibe nada
:   El estado se refiere al socket; Paxon no detecta un TNC mudo. En cuanto el TNC se comunica, el estado indica su versión y la velocidad
    del módem. Comprueba en el TNC que este ordenador esté puesto como destino.

«Datagramas descartados por suma de comprobación (FCS) errónea»
:   El TNC funciona con `ipkiss -c`. Desactiva **Comprobar la suma de verificación**.
