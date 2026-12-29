Por defecto, Paxon termina con la última ventana. Para la operación a distancia o sin vigilancia, el core puede funcionar con
independencia de ella.

## Fijar el modo {#modes}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Accesible desde otros ordenadores**.
2. Elige en la página **Funcionamiento sin ventana** uno de los cuatro modos.
3. Haz clic en **Aceptar** o **Aplicar**.

![La página «Funcionamiento sin ventana» con los cuatro modos](scene:without-window)

**solo mientras haya una ventana abierta**
:   Valor por defecto. Al salir, Paxon guarda las conexiones abiertas y las continúa en el siguiente inicio, siempre que la estación
    remota mantenga aún el enlace. Si [PaxNet](page:paxnet-overview) está activado, el core sigue funcionando hasta que cierres la sesión.

**tras cerrar, hasta que cierres la sesión**
:   Después de la última ventana, el core sigue activo en segundo plano. Una ventana nueva toma las conexiones existentes.

**desde tu inicio de sesión, también sin ventana (servicio para ti)**
:   El core se inicia con tu sesión y usa la configuración, los permisos y la tarjeta de sonido de tu cuenta de usuario.

**desde el arranque del ordenador, también sin sesión (servicio del ordenador)**
:   El core se inicia con el sistema. Este modo es adecuado para un ordenador de radio en el que nadie inicia sesión.

«Ahora» muestra debajo el modo actual, el tiempo en marcha y el número de ventanas. Al cambiar de modo, Paxon elimina el servicio
anterior; sus datos se conservan.

## Servicio para ti {#user-service}

| Sistema | Realización |
|---|---|
| Linux | unidad systemd `paxon-core.service` del usuario |
| macOS | LaunchAgent `app.paxon.core`, en los ajustes del sistema entre los ítems de inicio |
| Windows | tarea al iniciar sesión |

systemd termina los servicios de un usuario con su última sesión. Si el core debe seguir funcionando después, ejecuta
`loginctl enable-linger`.

## Servicio del ordenador {#system-service}

Su instalación exige derechos de administrador. El servicio trabaja con una cuenta propia y copia la configuración, las estaciones y los
textos a su carpeta de datos:

| Sistema | Carpeta de datos | Acceso para las ventanas de este ordenador |
|---|---|---|
| Linux | `/var/lib/paxon` | miembros del grupo `paxon` |
| macOS | `/Library/Application Support/Paxon NT` | miembros del grupo `_paxon` |
| Windows | `%ProgramData%\Paxon NT` | el usuario que ha instalado el servicio |

En Linux y macOS, Paxon añade tu cuenta al grupo; el cambio vale tras volver a iniciar sesión. En el servicio, la carpeta de recepción y
la de los comandos remotos están también en la carpeta de datos (`received` para los archivos recibidos).

Si el servicio aún tiene datos de una instalación anterior, Paxon pregunta si los actuales deben sustituirlos. Los sustituidos se quedan en
la subcarpeta `before <fecha>` de la carpeta de datos, también las claves de otros ordenadores; el servicio ya no las conoce entonces.

Una ventana con el archivo de configuración estándar trabaja a partir de entonces con el servicio en marcha, en lugar de iniciar un core
propio. En Windows, el servicio se llama `PaxonCore`, funciona como `LocalService` y recibe la regla de cortafuegos «Paxon NT Core» para
redes privadas y de dominio.

::: warning
En macOS, un servicio del ordenador no tiene acceso al micrófono. Con el [soundmodem](page:soundmodem) hace falta allí **desde tu inicio de
sesión, también sin ventana**. En Linux, el servicio accede a la tarjeta de sonido directamente por ALSA; si la ocupa una sesión de
escritorio, elige también el servicio para tu cuenta.
:::

Solo se puede instalar con el archivo de configuración estándar, no en una ventana iniciada con `--config` ni desde una AppImage.

## Pregunta al salir {#exit}

Si el core termina con la ventana y todavía hay una conexión, Paxon pregunta al cerrar:

- **Seguir en segundo plano** mantiene las conexiones sin ventana.
- **Salir** las guarda para el siguiente inicio.

**No volver a preguntar** adopta la respuesta de forma permanente. Si es seguir en segundo plano, equivale al segundo modo.

## Detener el core {#stop}

**Detener Paxon del todo**, en la misma página, termina el core y todas las ventanas; las de otros ordenadores también pierden su
conexión. Un servicio instalado vuelve a iniciarse con la siguiente sesión o el siguiente arranque del ordenador.

## Solución de problemas {#trouble}

«Tu cuenta de usuario no puede trabajar con él»
:   La cuenta no pertenece al grupo del servicio, o no has vuelto a iniciar sesión desde que se añadió.

El servicio no se inicia
:   La causa está en `paxon-core.log`, en la carpeta de datos; en Linux también en `journalctl -u paxon-core`, en macOS en el registro del
    sistema y en Windows en el Visor de eventos, con el origen `PaxonCore`. Allí figuran también las conexiones rechazadas.

El servicio no puede acceder al puerto serie
:   En Linux, la cuenta `paxon` debe pertenecer al grupo del dispositivo, normalmente `dialout`: `sudo usermod -aG dialout paxon` y después
    `sudo systemctl restart paxon-core`.
