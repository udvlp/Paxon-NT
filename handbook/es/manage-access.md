El portátil lleva una lista de los ordenadores con los que trabaja; el ordenador de radio, una lista de los que permite.

## Lista de ordenadores {#list}

**Gestionar**, al final de la lista de la barra de menús, abre el diálogo **Gestionar ordenadores**.

![El diálogo «Gestionar ordenadores»](scene:manage-computers)

- **Nombre corto** cambia el nombre en la barra de menús.
- **Subir** y **Bajar** fijan el orden.
- **Quitar** borra del portátil la entrada junto con su clave. En el ordenador de radio, el acceso se mantiene hasta que se bloquee allí.
- **Cambiar acceso** sustituye la dirección, la clave y el relé.

## Cambiar un acceso {#change}

Es necesario tras una clave nueva, una dirección nueva o si el relé se activa más tarde:

1. Elige el ordenador y haz clic en **Cambiar acceso**.
2. Pega la nueva línea de acceso o cambia los datos en **A mano**.
3. Haz clic en **Aceptar**. Paxon prueba la conexión; si no se llega al ordenador de radio, **Aplicar igualmente** guarda el acceso sin
   comprobarlo.
4. Cierra **Gestionar ordenadores** con **Aceptar**.

Si el cambio afecta al ordenador en uso, vale a partir del siguiente inicio de Paxon.

## Ordenadores permitidos {#allowed}

En el ordenador de radio, **Accesible desde otros ordenadores** muestra en **Ordenadores permitidos** cada acceso dado, con la fecha de la
última conexión.

- **Bloquear** desconecta el ordenador de inmediato e invalida su clave, también en el relé.
- **Permitir un ordenador** con un nombre existente genera una clave nueva; la antigua deja de valer.

Usa un nombre propio para cada ordenador; no se distinguen mayúsculas y minúsculas. Así se puede bloquear un aparato perdido sin renovar los
demás accesos.

::: since 4.0.4061
**Accesible desde otros ordenadores** se abre también desde el portátil mientras trabaja con el ordenador de radio, cuyo nombre figura en el
título. La dirección de red, el relé, los servidores KISS y AGWPE y los ordenadores permitidos son entonces los del ordenador de radio. Cada
ordenador permitido puede permitir otros y bloquearlos. Por eso, si pierdes un aparato, comprueba que la lista no contenga entradas
desconocidas.

Paxon pregunta antes de que el portátil se cierre a sí mismo el acceso:

- Se cambia o se desactiva la dirección de red o el relé por el que está conectado.
- Paxon en el ordenador de radio debe terminar con la última ventana o de inmediato.
- Se bloquea su propio acceso o este recibe una clave nueva.

Para permitir y bloquear ordenadores desde el portátil, el core del ordenador de radio necesita al menos la versión 4.0.4061. Los servicios
se configuran en el propio ordenador de radio.
:::

## Versiones {#versions}

Al conectarse, la ventana y el core intercambian sus versiones. Versiones distintas trabajan juntas mientras coincida el protocolo. Si no,
Paxon indica ambas versiones y el lado que hay que actualizar. La ventana solo ofrece dispositivos de un tipo más reciente si el core los
conoce; una ventana más antigua no los muestra.

| Core en el ordenador de radio | Qué hacer |
|---|---|
| más antiguo que la ventana | Paxon ofrece actualizar el otro lado |
| más reciente que la ventana | [actualizar Paxon en el portátil](page:updates) |

## Actualizar el otro lado {#update}

Si el core es más antiguo, en la barra de menús aparece, a la izquierda del ordenador, un botón resaltado con «Core» y la versión del
portátil. Un clic en él actualiza el otro lado. «Actualizar …» en la lista de ordenadores hace lo mismo.

El ordenador de radio descarga de GitHub la misma versión que funciona en el portátil, comprueba la suma, la instala y se reinicia. Durante
unos minutos no está accesible; después reanuda las conexiones de radio.

::: since 4.0.4066
Mientras el otro lado instala, el botón está en gris.
:::

| Instalación en el ordenador de radio | Actualización desde el portátil |
|---|---|
| Paquetes de Linux, core como servicio del ordenador | sí |
| Paquetes de Linux, demás modos | no; gestor de paquetes del ordenador de radio |
| AppImage, macOS | sí |
| Windows, core como servicio del ordenador | sí |
| Instalador de Windows, demás modos | solo con una ventana abierta en el ordenador de radio |
| ZIP, `tar.gz` | no |

## Solución de problemas {#trouble}

«Paxon en … no puede actualizarse solo»
:   El mensaje indica el motivo, casi siempre el tipo de instalación según la tabla anterior. Actualiza el ordenador de radio a mano.

«falta el servicio PaxonCoreUpdate …»
:   El servicio de Windows procede de una versión más antigua. Ejecuta como administrador en el ordenador de radio
    `paxon-core --install-service --system`.

«… ya tiene esta versión o una más reciente»
:   La actualización ya se ha hecho. Paxon vuelve a conectarse tras el reinicio del core.
