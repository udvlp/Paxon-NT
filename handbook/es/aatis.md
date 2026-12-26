Los módems USB de AATiS, el grupo de trabajo alemán de radioafición y telecomunicación en la escuela, funcionan como dispositivos HID, sin
controladores y sin puerto serie. La capa 2 y el acceso al canal funcionan en Paxon.

## Dispositivos adecuados {#hardware}

| Dispositivo | Modos |
|---|---|
| AATiS AS296 | AFSK a 1200 baudios, FSK a 4800 y 9600 baudios |
| AATiS AS607 | como el AS296 |

El transceptor PR430 tiene un [tipo de dispositivo propio](page:pr430).

## Requisitos {#needs}

- módem con cable USB,
- conexión con el equipo de radio; para 4800 y 9600 baudios, una toma de datos con acceso directo al discriminador y al modulador.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `AATiS`.
2. **Módem** se deja vacío si hay un solo módem; si no, elígelo de la lista.
3. Elige el **Modo**.
4. Haz clic en **OK** y después en **Aplicar**.

| Modo | Uso |
|---|---|
| `1200` | AFSK, habitual en 2 m |
| `9600`, `4800` | FSK, habitual en 70 cm |
| `9600/1200`, `1200/9600` | tráfico por satélite con velocidades distintas en el enlace ascendente y el descendente |

El estado indica el módem, el modo y la versión del firmware.

## Permiso en Linux {#linux}

El acceso al dispositivo HID exige una regla udev. Los paquetes para Debian, Fedora y Arch la instalan; con el `tar.gz` hay que copiarla a
mano y después volver a enchufar el módem:

```
sudo cp 70-paxon-aatis.rules /etc/udev/rules.d/
```

## Solución de problemas {#trouble}

No se encuentra el módem
:   Vuelve a enchufarlo. En Linux, comprueba el [permiso](page:aatis#linux). Ningún otro programa debe tener abierto el módem.

La estación remota no responde
:   Comprueba la línea de PTT, la desviación y el TXDELAY; por defecto es 25, es decir, 250 ms.

No se recibe nada
:   Abre el squelch y comprueba el **Modo**.
