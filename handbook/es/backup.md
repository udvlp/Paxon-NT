Una copia de seguridad reúne en un archivo la configuración, la base de datos de estaciones, los sonidos y las claves PGP de las
estaciones. Se puede restaurar en cualquiera de los sistemas operativos admitidos.

## Hacer una copia de seguridad {#make}

![El diálogo «Copia de seguridad»](scene:backup)

1. Elige **Archivo › Copia de seguridad**.
2. Decide qué más debe incluir:
    - **Incluir los textos de los canales**: contenido de las consolas.
    - **Incluir contraseñas y claves, cifradas**: exige una contraseña para la copia. Sin esa contraseña solo se pierden los datos de
      acceso; el resto del contenido sigue siendo legible.
3. Haz clic en **Hacer copia** y elige dónde guardarla.

Sin la segunda opción, la copia no contiene contraseñas.

::: since 4.0.4069
Con la BBS integrada aparece además **Incluir los mensajes de la BBS**. Los mensajes ajenos no deben acabar en manos de terceros.
:::

## Restaurar una copia de seguridad {#restore}

1. Elige **Archivo › Copia de seguridad** y haz clic en **Restaurar**.
2. Elige el archivo. Paxon muestra su fecha y su contenido.
3. Si hace falta, introduce la contraseña de la copia y haz clic en **Abrir**.
4. Elige las partes que quieres recuperar y haz clic en **Restaurar**.

Paxon corta todas las conexiones y se reinicia. El estado anterior, con sus contraseñas, se conserva en la carpeta `Backups`, junto a la
configuración, y se puede restaurar del mismo modo.

Las claves con las que otros ordenadores acceden a este son una opción aparte. Recupéralas solo si el ordenador sustituye al de la copia;
dos ordenadores con las mismas claves se estorban mutuamente.

::: tip
Después de trasladarte a otro ordenador, comprueba en **Herramientas › Configuración › Dispositivos** los puertos serie y las tarjetas de
sonido; por lo general, sus nombres cambian.
:::

## Paquete de diagnóstico {#diagnosis}

El **Paquete de diagnóstico** del mismo diálogo contiene registros, versiones, nombres y tamaños de los archivos de Paxon y la
configuración sin contraseñas ni claves, pero con indicativos y direcciones. Pásalo solo a quien corresponda.

## Carpeta de datos {#folders}

| Sistema | Carpeta |
|---|---|
| Linux | `~/.config/paxon` |
| macOS | `~/Library/Application Support/Paxon` |
| Windows | `%APPDATA%\Paxon` |

Sal de Paxon antes de modificar a mano los archivos que contiene. El contenido se describe en [Carpetas y archivos](page:reference#files).
