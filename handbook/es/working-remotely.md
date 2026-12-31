Una vez añadido un ordenador de radio, la ventana trabaja con el core de allí. El manejo y los diálogos son los del uso local; hay
diferencias con los archivos, con varias ventanas y cuando se interrumpe la conexión.

## Cambiar de ordenador {#switch}

El nombre a la derecha de la barra de menús abre la lista de ordenadores. Con el teclado la abre `Ctrl` con la tecla a la izquierda del `1`.

![La lista de ordenadores en la barra de menús](scene:computers)

- La primera entrada es el ordenador propio, reconocible por el añadido «(local)».
- Una pantalla junto al nombre representa el ordenador propio; un globo terráqueo, otro ordenador.
- El punto del símbolo está en verde si hay conexión y, si no, en rojo.
- La descripción emergente indica la versión, el modo, el tiempo en marcha y el número de ventanas, además de la dirección y la conexión al
  relé.

Al cambiar, las conexiones de radio de ambos ordenadores se mantienen, siempre que el core de allí
[siga funcionando sin ventana](page:without-window). En el siguiente inicio, Paxon se conecta al último ordenador elegido.
La ventana lleva las listas del diálogo **Conectar** por separado para cada ordenador.

## Enviar archivos {#send}

[Enviar archivos](page:send-files) selecciona archivos del portátil. Paxon los sube primero al ordenador de radio; la barra de estado
muestra el progreso. Después empieza la transferencia por radio. A partir de ese momento, una interrupción de la conexión con el portátil ya
no la afecta. Si la estación remota se desconecta durante la subida, Paxon no envía el archivo y lo indica.

## Recoger archivos {#fetch}

Los archivos recibidos están en el ordenador de radio. «Archivos en …», en el menú **Archivo**, muestra sus carpetas, empezando por la de
recepción:

1. Elige el archivo; con **Carpeta superior** llegas a las demás carpetas y unidades.
2. Haz clic en **Descargar** y elige dónde guardarlo en el portátil.

![La carpeta de recepción del ordenador de radio](scene:computer-files)

Los archivos de claves no se pueden descargar. La misma vista aparece al elegir una carpeta en la configuración, ya que esta se encuentra en
el ordenador de radio.

## Varias ventanas {#windows}

Varias ventanas pueden trabajar a la vez con un mismo core, por ejemplo una en el ordenador de radio y otra en el portátil. Todas muestran
las mismas conexiones, consolas y ajustes; el texto enviado aparece en todas partes. El área de entrada pertenece a cada ventana.

Si dos ventanas cambian los ajustes a la vez, vale el primer cambio. La otra ventana comunica de qué ordenador procede y adopta el nuevo
estado; repite entonces tu cambio.

En el mismo ordenador, volver a iniciar el programa solo abre una segunda ventana si en **Funcionamiento sin ventana** está activada la
opción **Iniciar Paxon de nuevo abre otra ventana con las mismas conexiones**.

## Conexión interrumpida {#interrupted}

Si se corta la conexión con el ordenador de radio, a los tres segundos aparece un aviso sobre las consolas:

![Aviso de la conexión interrumpida con el ordenador de radio](scene:link-lost)

- Paxon vuelve a conectar por sí mismo, al final cada diez segundos. **Intentar ahora** provoca un intento inmediato.
- **Trabajar en este ordenador** cambia al core local.
- Mientras tanto, el ordenador de radio continúa las conexiones de radio y las transferencias en curso. Al volver la conexión, las consolas
  muestran el texto recibido entretanto.
- Las líneas escritas durante la interrupción no se envían, tampoco más tarde. El aviso indica cuántas son.

Si el ordenador de radio no está accesible al iniciar el programa, Paxon repite el intento mientras la pregunta esté abierta.
**Trabajar en este ordenador** inicia en su lugar el core local.

## Limitaciones {#limits}

- Los servicios se configuran en el propio ordenador de radio, no desde el portátil. Sobre los accesos, véase
  [Ordenadores permitidos](page:manage-access#allowed).
- **Archivo › Copia de seguridad** abarca solo el ordenador propio. El ordenador de radio se copia allí o con
  [`paxon-core --backup`](page:server#backup).
- Cada ventana emite los sonidos y las notificaciones según sus propios ajustes.

## Solución de problemas {#trouble}

La conexión se corta una y otra vez
:   Comprueba la wifi y las funciones de ahorro de energía de ambos ordenadores. El ordenador de radio no debe entrar en suspensión.

«… ya no conoce este ordenador»
:   La clave se ha bloqueado o sustituido. Permite allí de nuevo el ordenador e introduce la nueva línea de acceso con
    **Introducir un acceso nuevo**.

«Paxon en el otro ordenador es demasiado antiguo …»
:   La función requiere una versión más reciente en el ordenador de radio; véase
    [Actualizar el otro lado](page:manage-access#update).
