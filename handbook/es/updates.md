Paxon puede buscar nuevas versiones en GitHub e instalarlas. La configuración y los datos se conservan.

## Búsqueda automática {#automatic}

Si lo has aceptado en el primer inicio, Paxon consulta en cada inicio y después cada hora. El ajuste se llama
**Comprobar regularmente si hay una nueva versión de Paxon** y está en **Herramientas › Configuración › Avanzado**.

La consulta va a `api.github.com`. GitHub conoce así la dirección IP, el momento y la versión del programa (`User-Agent: Paxon-NT/…`),
nada más.

Una nueva versión aparece como botón resaltado con su número en la barra de menús, a la izquierda del ordenador. Un clic en él la descarga,
la instala y reinicia Paxon. Después reanuda las conexiones existentes. Con ZIP y `tar.gz`, el clic abre la página de descarga.

## Búsqueda manual {#now}

La búsqueda manual consulta GitHub aunque la automática esté desactivada.

1. Elige **Info › Buscar actualizaciones**.
2. Confirma con **Sí** la instalación de la versión encontrada.
3. Paxon la descarga, la instala y se reinicia. Después reanuda las conexiones existentes igual que tras
   [salir](page:connecting#quit).

| Paquete | Instalación |
|---|---|
| Instalador de Windows | por Paxon; Windows pide derechos de administrador |
| macOS, AppImage | por Paxon |
| Paquetes de Linux | por Paxon, tras introducir la contraseña de administrador |
| ZIP, `tar.gz` | a mano; Paxon abre la página de descarga |

## Verificación de la descarga {#check}

El paquete y `SHA256SUMS.txt` proceden de la misma publicación en GitHub. Solo se instala si coincide la suma de comprobación; en
Windows, además, solo con una firma válida del mismo editor que el programa instalado.

*Paquetes de Linux*
:   El sistema pide la contraseña mediante `pkexec`. Después, `paxon-core` descarga con derechos de root los paquetes `paxon-core` y
    `paxon`, los verifica y los instala con el gestor de paquetes. Antes de reiniciarse, Paxon pregunta.

*AppImage*
:   Si el archivo se llama como en la publicación (`Paxon-<version>-x86_64.AppImage`), también el nuevo lleva el nombre de la publicación.
    Si lo has renombrado, conserva su nombre.

Si Paxon funciona en segundo plano o sin ventana, también esa parte se sustituye y se reinicia.

## Cambios {#whats-new}

Todos los cambios están en el [registro de cambios](https://github.com/udvlp/Paxon-NT/blob/main/CHANGELOG.md), en inglés. La versión
instalada la muestra **Info › Acerca de**.

## Solución de problemas {#trouble}

«La búsqueda de una nueva versión ha fallado»
:   No hay conexión con GitHub, por ejemplo por falta de acceso a Internet o por un cortafuegos. Paxon repite la búsqueda.

«Paxon NT … no se puede instalar desde aquí, porque …»
:   En Linux falta `pkexec` o, en la sesión, un agente polkit que pida la contraseña. Instala los paquetes a mano.

«No se ha podido descargar Paxon NT …»
:   Descarga el paquete a mano e [instálalo](page:install) sobre la versión existente.
