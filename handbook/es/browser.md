La ventana de Paxon funciona también como página web en el navegador de un ordenador: [desktop.paxon.app](https://desktop.paxon.app/). No se
instala nada. El manejo y los diálogos son los de la ventana instalada; de los dispositivos y las conexiones se encarga el core en el
*ordenador de radio*. Para móviles y tabletas está en su lugar la aplicación [Paxon Remote](https://remote.paxon.app/).

## Requisitos {#needs}

- Un navegador de escritorio actual con JavaScript y WebAssembly.
- En el ordenador de radio, Paxon NT a partir de la versión 4.0.4037. El core sigue funcionando allí también
  [sin ventana](page:without-window).
- Un camino por `wss://`, por regla general el [relé](page:relay). Una página cargada por HTTPS no puede abrir WebSockets sin cifrar (`ws://`)
  a otros ordenadores; por eso, con una dirección de la [red local](page:lan) no se establece la conexión.

## Configurar el acceso {#setup}

En el ordenador de radio:

1. [Activa el relé](page:relay#radio-computer).
2. En **Accesible desde otros ordenadores**, haz clic en **Permitir un ordenador**, pon un nombre, por ejemplo `browser-laptop`, y haz clic en
   **Permitir**.
3. Pasa la línea de acceso `paxon://connect?…` al ordenador del navegador.

En el navegador:

4. Abre [desktop.paxon.app](https://desktop.paxon.app/). Aparece el diálogo **Añadir otro ordenador**.
5. Pega la línea en **Línea de acceso** con `Ctrl+V`. La página no la toma por sí misma del portapapeles.
6. Haz clic en **Aceptar**. Paxon prueba la conexión y cambia al ordenador de radio.

En adelante, la página se conecta por sí misma al último ordenador elegido. Otros ordenadores se añaden [a la derecha de la barra de
menús](page:working-remotely#switch), como en la ventana instalada.

La línea de acceso también se puede añadir a la dirección detrás de un `#`: `https://desktop.paxon.app/#paxon://connect?…`. El navegador no
transmite esa parte al servidor web, y la página la quita de inmediato de la barra de direcciones.

::: warning
La línea de acceso contiene la clave y da [acceso completo](page:remote-overview#security). No pases nunca la dirección con la línea añadida
ni la guardes como marcador. Cada navegador recibe un acceso propio, para poder bloquearlo por separado.
:::

## Datos guardados {#storage}

Los ajustes de la ventana, las áreas de entrada, la lista de ordenadores y sus claves están en el almacenamiento local del navegador. Si se
borran los datos del sitio web, se pierden; los datos del ordenador de radio no se ven afectados.

En un ordenador ajeno:

1. Abre la página en una ventana privada y ciérrala después de usarla.
2. Bloquea después el acceso en el ordenador de radio, en **Ordenadores permitidos**; véase [Accesos](page:manage-access#allowed).

## Cierre e interrupción {#interrupted}

Las conexiones de radio las mantiene el core. Se conservan cuando cierras o recargas la página o falla la red, siempre que el core
[siga funcionando sin ventana](page:without-window). Tras una interrupción, la página vuelve a conectarse por sí misma; las consolas muestran
entonces el texto recibido entretanto. Las líneas escritas durante la interrupción [no se envían](page:working-remotely#interrupted).

En cada navegador, Paxon solo está activo en una pestaña. Una segunda pestaña ofrece con «Usarlo aquí» hacerse cargo de la ventana; la
primera la cede entonces.

## Diferencias con la ventana instalada {#differences}

| Función | En el navegador |
|---|---|
| Diálogos | marcos dentro de la página |
| [Enviar archivos](page:send-files) | selector de archivos del navegador, o arrastrar a la ventana |
| Archivos recibidos | se quedan en la carpeta de recepción del ordenador de radio; se recogen con [«Archivos en …»](page:working-remotely#fetch) |
| Archivos que guarda la ventana (texto de una consola, [grabación](page:monitor#record), archivos recogidos) | descargas del navegador |
| **Pegar** en el menú contextual | el navegador pide permiso; `Ctrl+V` no lo necesita |
| Sonidos | solo tras el primer clic en la página; un archivo de sonido propio de más de 1 MB solo se conserva hasta que cierres la página |
| Notificaciones | con permiso; el navegador lo pide al activarlas o con la primera notificación |
| Teclas del navegador | `Ctrl+W`, `Ctrl+N` y `Ctrl+T` no llegan a Paxon |
| Actualización | no hace falta; la página es siempre la versión más reciente y, para un core con un protocolo más antiguo, carga la que le corresponde |

No se incluyen:

- un core propio con dispositivos ni la configuración de servicios,
- la [copia de seguridad](page:backup) ni la búsqueda de versiones nuevas,
- la firma con [PGP](page:pgp); las firmas recibidas las sigue comprobando el ordenador de radio,
- la [actualización del otro lado](page:manage-access#update).

## Solución de problemas {#trouble}

«No se puede llegar al otro ordenador»
:   El ordenador de radio está apagado o no está conectado al relé, o el acceso contiene solo una dirección. Activa el relé, permite después de
    nuevo el navegador con el mismo nombre y usa la nueva línea de acceso.

«La línea de acceso no contiene ningún relé…»; **Aceptar** sigue en gris
:   El relé no estaba activado en el ordenador de radio al permitir el navegador. Actívalo, permite después de nuevo el navegador con el mismo
    nombre y usa la nueva línea de acceso.

«El otro ordenador no conoce esta clave»
:   El acceso se ha bloqueado o se ha dado de nuevo con el mismo nombre. Permite otra vez el navegador.

«Paxon en el otro ordenador es demasiado antiguo …»
:   En el ordenador de radio funciona una versión anterior a la 4.0.4037. Actualízala allí.

«Paxon ya está abierto en otra pestaña.»
:   «Usarlo aquí» trae la ventana a esta pestaña.

«Paxon se ha detenido por un error.»
:   «Recargar» inicia la ventana de nuevo. Las conexiones de radio se mantienen.

La página pide un acceso cada vez que se abre
:   El navegador borra los datos del sitio web al cerrarse, o la ventana es privada.

No hay sonidos o notificaciones
:   Haz clic una vez en la página. Comprueba en los ajustes del navegador si la página puede mostrar notificaciones y reproducir sonido.
