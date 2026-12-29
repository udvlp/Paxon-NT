En un ordenador sin entorno gráfico basta el core. Se maneja con la ventana de otro ordenador. Esta página describe la instalación en Linux,
por ejemplo en una Raspberry Pi junto al equipo de radio.

## Requisitos {#needs}

- Linux con systemd, de 64 bits (`amd64`, `arm64`) o 32 bits (`i386`, `armhf`).
- Debian a partir de 12 (`armhf` a partir de 13), Raspberry Pi OS a partir de «bookworm» (32 bits a partir de «trixie»), Ubuntu a partir
  de 22.04 u otra distribución con glibc a partir de 2.35.
- Acceso por SSH o consola con derechos de administrador.
- Paxon con ventana en un segundo ordenador.

## Instalar el paquete {#install}

Descarga el paquete `paxon-core` de la [página de versiones](https://github.com/udvlp/Paxon-NT/releases/latest). La arquitectura la indica
`dpkg --print-architecture`; Raspberry Pi OS de 64 bits es `arm64`.

| Sistema | Comando |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install ./paxon-core_<version>_arm64.deb` |
| Fedora | `sudo dnf install ./paxon-core-<version>-1.x86_64.rpm` |
| Arch Linux, Manjaro | `sudo pacman -U paxon-core-<version>-1-x86_64.pkg.tar.zst` |

El paquete crea la cuenta `paxon` y la carpeta de datos `/var/lib/paxon`. El servicio todavía no queda activado.

## Activar el servicio {#service}

::: since 4.0.4060
La vía corta pregunta por el acceso para otros ordenadores y activa el servicio:

```
sudo paxon-core --setup-core
```

A la pregunta por el acceso responde `l` para la red local, `r` para el relé o `b` para ambos. Al final aparecen la clave, la línea de acceso,
el código QR y la dirección para el portátil; sigue allí con [Añadir otro ordenador](page:lan#laptop). Si hay un cortafuegos activo, abre el
puerto indicado, véase [Acceso desde la red local](page:server#network). Otra ejecución cambia el acceso. Los dispositivos y PaxNet quedan como están.

Los pasos uno a uno, a mano:
:::

```
sudo paxon-core --install-service --system
sudo paxon-core --status
```

El core funciona de inmediato y tras cada arranque del sistema. Tu cuenta se añade al grupo `paxon`; después de volver a iniciar sesión,
`--status` ya no necesita `sudo`.

## Acceso desde la red local {#network}

1. Abre la configuración con `sudo paxon-core --edit` e introduce la dirección y el puerto:

    ```toml
    [general]
    listen = "0.0.0.0:7040"
    ```

    `0.0.0.0` representa todas las redes del ordenador; una dirección concreta, solo su red. Sin puerto vale el 7040; sin `listen` solo se
    permite este ordenador. El core en marcha adopta un cambio de esta línea también sin reinicio. Al guardar, `--edit` comprueba el archivo
    y reinicia el servicio.

2. Si hay un cortafuegos activo, abre el puerto: `sudo ufw allow 7040/tcp`.

3. Permite el portátil:

    ```
    sudo paxon-core --system --add-client laptop --qr
    ```

La salida contiene la clave, la línea de acceso y el código QR. En el portátil sigue
[Añadir otro ordenador](page:lan#laptop) con la dirección del servidor.

## Acceso a través del relé {#relay}

```
sudo paxon-core --system --relay wss://relay.paxon.app
sudo paxon-core --system --add-client laptop --qr
```

Para esto no hacen falta `listen` ni redirigir puertos. El primer comando muestra el ID de relé; ejecútalo antes de `--add-client` para que la
línea de acceso contenga el relé. `--relay off` lo desactiva. Sobre la privacidad, véase [A través del relé](page:relay#privacy).

## Servidores para otros programas {#programs}

Sin ventana, los [servidores KISS y AGWPE](page:other-programs) se activan en el archivo de configuración:

```toml
[programs.kiss]
on = true
port = 8001
network = true
allowed = ["192.168.1.20"]
```

`[programs.agwpe]` tiene las mismas claves, con el puerto 8000 por defecto. `network` abre el servidor a otros ordenadores, `allowed` lo
limita a direcciones o redes, `radio` a un canal de radio con el nombre que da `--check`, y `sent = true` entrega a los programas también las
tramas transmitidas. `--status` muestra el estado de los servidores.

## Gestionar los accesos {#clients}

| Comando | Efecto |
|---|---|
| `sudo paxon-core --system --clients` | muestra el nombre, la fecha del permiso y la última conexión |
| `sudo paxon-core --system --remove-client laptop` | bloquea la clave |
| `sudo paxon-core --system --add-client laptop` | genera una clave nueva, la antigua deja de valer |

`--system` se refiere a la configuración del servicio. Sin esta opción, los comandos valen para la configuración del usuario que ha iniciado
sesión.

## Configurar los dispositivos {#devices}

Los indicativos y los dispositivos se configuran desde el portátil en **Herramientas › Configuración**. `paxon-core --list-devices` muestra
los puertos serie, módems y tarjetas de sonido del servidor.

La cuenta `paxon` pertenece a los grupos `dialout` (Arch Linux: `uucp`), `audio` y `plugdev`. Si un puerto exige otro grupo, indícalo en
`sudo usermod -aG <group> paxon` y reinicia el servicio.

## Copia de seguridad {#backup}

```
sudo paxon-core --system --backup /root/paxon.zip --with-keys
```

`--with-keys` incluye las contraseñas y las claves cifradas y pide una contraseña. Para restaurar, se detiene el servicio. Allí,
`--with-keys` se refiere solo a las claves para otros ordenadores y para el relé; omítelo si el ordenador no sustituye al de la copia:

```
sudo systemctl stop paxon-core
sudo paxon-core --system --restore /root/paxon.zip --with-keys
sudo systemctl start paxon-core
```

## Actualización {#update}

```
sudo paxon-core --install-update latest
```

El comando descarga los paquetes de la última versión, los comprueba, los instala y reinicia el servicio. Como alternativa,
[el portátil actualiza el otro lado](page:manage-access#update). El servicio no se actualiza por sí solo. Si se desinstala el paquete,
termina.

::: since 4.0.4061
`paxon-core --self-update` encarga la misma actualización al servicio en ejecución y espera hasta que funcione con la nueva versión. No
requiere `sudo`; basta con que tu cuenta pertenezca al grupo `paxon`.
:::

## Registro y estado {#log}

| Comando | Salida |
|---|---|
| `paxon-core --status` | estado de los dispositivos, con `--json` legible por máquina; código de salida 0 sin fallos, 1 con algún fallo, 2 sin un core en marcha |
| `journalctl -u paxon-core -f` | registro continuo |
| `sudo paxon-core --check --system` | comprobación de la configuración sin cambios |
| `sudo paxon-core --system --diagnosis problem.zip` | paquete de diagnóstico sin contraseñas |

Todas las opciones están en la [referencia](page:reference#core).

## Otros sistemas {#other-systems}

| Sistema | Instalación |
|---|---|
| Linux sin paquete | `paxon-core` del `tar.gz`; AppImage, solo como servicio del usuario: `./Paxon-<version>-x86_64.AppImage --core --install-service --user` |
| Linux sin systemd | `paxon-core --service --config <file>` desde el sistema de inicio; el código fuente incluye un [ejemplo para OpenRC](https://github.com/udvlp/Paxon-NT/blob/main/packaging/linux/paxon-core.openrc) |
| macOS | `/Applications/Paxon.app/Contents/MacOS/paxon-core --install-service` |
| Windows | opción «Instalar Paxon Core como servicio» del instalador (desatendido: `/S /SERVICE`); también crea la regla del cortafuegos para redes privadas y de dominio |

## Solución de problemas {#trouble}

`the core does not start without its settings`
:   `paxon.toml` no se puede leer. La línea anterior indica el lugar. Corrígelo con `sudo paxon-core --edit`; el servicio vuelve a intentar
    el inicio por sí mismo.

`Permission denied` con `paxon.toml`
:   `sudo chown paxon:paxon /var/lib/paxon/paxon.toml`

El portátil no llega al servidor
:   Tras el inicio, el registro contiene «listens for other computers on 0.0.0.0:7040». Si falta la línea, `listen` no está puesto o el puerto
    está ocupado. En caso contrario, lo bloquea un cortafuegos.

El portátil comunica una clave desconocida
:   El acceso se dio sin `--system` y por eso no vale para el servicio.
