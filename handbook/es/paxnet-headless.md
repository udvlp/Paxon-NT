Sin entorno gráfico, PaxNet funciona en el programa `paxon-core` como servicio. El paquete, el servicio y el acceso desde el portátil se
describen en [Servidor y Raspberry Pi](page:server); esta página trata del nodo.

## Configurar mediante preguntas {#setup}

```
sudo paxon-core --setup-paxnet
```

El comando pregunta en alemán o inglés por el indicativo y los SSID, los puertos, los vecinos, los textos, la contraseña de sysop y el acceso
para otros ordenadores. Intro adopta el valor entre paréntesis. Solo al final se guardan los ajustes y se reinicia el servicio. Si se vuelve a
ejecutar, cambia los ajustes existentes.

Como alternativa, el nodo se configura desde el portátil en **Herramientas › PaxNet**.

## Archivo de configuración {#file}

```
sudo paxon-core --edit
```

abre `/var/lib/paxon/paxon.toml` y comprueba el archivo antes de aplicarlo. PaxNet es en él un dispositivo con `type = "node"`:

```toml
[[devices]]
type = "axudp"
host = "db0abc.example.org"
name = "DB0ABC"

[[devices]]
type = "node"
call = "DB0XYZ"
ssid_high = 3
greeting = "Digipeater Example Hill"
port_numbers = ["1 AXUDP10093 DB0ABC"]
links = ["1 DB0ABC"]
```

- `port_numbers` asigna números a los nombres de los puertos. Los nombres los muestra `paxon-core --check --system`: primero introduce los
  dispositivos, luego comprueba y después copia los nombres.
- Los puertos serie van en el archivo con su nombre permanente de `/dev/serial/by-id`; `paxon-core --list-devices` los muestra.
- El core reescribe el archivo. Los comentarios se pierden.

Todas las claves y ejemplos para AXUDP, KISS y dos canales de radio con BBS están en la
[guía del código fuente](https://github.com/udvlp/Paxon-NT/blob/main/PAXNET.md), en inglés. También va incluida en el paquete.

## Permisos y puertos {#rights}

| Dispositivo | Necesario |
|---|---|
| AXUDP | puerto UDP en el cortafuegos, por ejemplo `sudo ufw allow 10093/udp`; detrás de NAT, una redirección de puertos |
| AXIP | `CAP_NET_RAW` |
| IPKISS | `CAP_NET_BIND_SERVICE` para el puerto UDP 93, con AXIP `CAP_NET_RAW` |

El servicio recibe permisos con `sudo systemctl edit paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

Después reinícialo con `sudo systemctl restart paxon-core.service`.

## Estado {#status}

```
sudo paxon-core --status
```

indica los puertos, los vecinos, el número de destinos y las estaciones conectadas. El código de salida es 0 si no hay fallos; con `--json`, la
salida sirve para una supervisión automática.

## Prompt en el terminal {#node}

```
sudo paxon-core --node DL1ABC
```

te conecta al nodo con tu indicativo, sin contraseña como [sysop](page:paxnet-sysop#commands). `QUIT` o Ctrl+D termina la conexión. Los
miembros del grupo `paxon` no necesitan `sudo` para ninguno de los dos comandos.

## Solución de problemas {#trouble}

`paxon-core --check --system` comunica erratas, líneas ilegibles, puertos desconocidos y permisos que faltan
:   El código de salida es 0 si no hay nada que objetar.

El nodo no arranca
:   `journalctl -u paxon-core -n 50` muestra la causa, casi siempre un puerto cuyo dispositivo falta o un error en el archivo.
