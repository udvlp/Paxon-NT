Esta página describe la operación a distancia en la red local. Los dispositivos y las conexiones están en el *ordenador de radio* y se
manejan desde un segundo ordenador, aquí el *portátil*. Paxon está instalado en ambos, a ser posible en la misma versión.

## Configurar el ordenador de radio {#radio-computer}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Accesible desde otros ordenadores**.
2. Elige en la página **Acceso** la opción **En la red local** y haz clic en **Aplicar**.
3. Anota la dirección que aparece debajo, en la imagen `192.0.2.34`. En **Más** se puede ajustar otra dirección o un puerto distinto del
   7040.

![El diálogo «Accesible desde otros ordenadores» con un portátil permitido](scene:remote-access)

Cada ordenador que se conecta necesita una clave propia:

4. Haz clic en **Permitir un ordenador**.
5. Ponle un nombre, por ejemplo `laptop`, y haz clic en **Permitir**.
6. Pasa al portátil la *línea de acceso* mostrada con **Copiar**.

![La línea de acceso para el portátil como código QR y como texto](scene:allow-computer)

::: warning
La línea de acceso contiene la clave. Quien la tenga y llegue a la red puede transmitir con tu indicativo. Pásala por un medio seguro y
borra después las copias.
:::

## Configurar el portátil {#laptop}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Añadir otro ordenador**.
2. Pega la línea en **Línea de acceso**; del portapapeles la toma Paxon por sí mismo. El campo se vacía una vez evaluada.
3. Haz clic en **A mano** e introduce en **Dirección** la dirección del ordenador de radio: `192.0.2.34`. Sin relé no está incluida en la
   línea de acceso.
4. **Nombre corto** fija el nombre en la barra de menús, por ejemplo `funkpc`; si se deja vacío, vale el nombre del otro ordenador.
5. Haz clic en **Aceptar**.

![El diálogo «Añadir otro ordenador» con la dirección del ordenador de radio](scene:add-computer)

Paxon prueba la conexión. Si no se establece, el diálogo indica el motivo y, si quieres, añade el ordenador de todos modos.

Paxon cambia al ordenador de radio. En la barra de menús aparece `funkpc` con un globo terráqueo y las consolas muestran el historial de
allí. En el siguiente inicio, el portátil restablece la conexión por sí mismo.

## Cambiar de ordenador {#switch}

Un clic en el nombre del ordenador abre la lista; la primera entrada es el tuyo. Al cambiar, las conexiones de radio existentes se
mantienen.

Paxon tiene que estar en marcha en el ordenador de radio; para el uso sin ventana abierta, véase
[Funcionamiento sin ventana](page:without-window). De los archivos, de varias ventanas y de las interrupciones se ocupa
[Trabajar en el otro ordenador](page:working-remotely).

## Bloquear un acceso {#block}

En el ordenador de radio, elige la entrada en **Ordenadores permitidos** y haz clic en **Bloquear**. La conexión se corta de inmediato y la
clave deja de valer. Si pierdes un ordenador, hazlo sin demora.

## Solución de problemas {#trouble}

«No se puede llegar al otro ordenador»
:   Comprueba que Paxon esté en marcha en el ordenador de radio y que la dirección sea correcta. Su cortafuegos debe permitir el puerto TCP
    7040 desde la red local, en Linux con ufw mediante `sudo ufw allow 7040/tcp`, en Windows permitiendo el acceso en redes privadas.

«El otro ordenador no conoce esta clave»
:   El acceso está bloqueado o se ha vuelto a dar con el mismo nombre. Permite de nuevo el ordenador y usa la nueva línea de acceso.

Al cabo de un tiempo, la conexión ya no se establece
:   El ordenador de radio ha recibido otra dirección por DHCP. Configura en el router una asignación fija.

**Aceptar** está en gris
:   El texto de encima indica lo que falta.
