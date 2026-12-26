Paxon NT sustituye a Paxon 3 y se puede instalar junto a él. En el primer inicio en Windows toma su configuración y su base de datos de
estaciones.

## Datos que se conservan {#taken}

- indicativos propios, canales, pantalla, colores y filtros del monitor,
- dispositivos con sus parámetros,
- carpetas, textos, comandos remotos y sonidos,
- base de datos de estaciones con nombres, contraseñas y notas,
- posiciones de las ventanas y últimas estaciones llamadas.

Esto ocurre una sola vez; Paxon 3 no se modifica. Los cambios que hagas allí más tarde ya no se transfieren. Los dos programas no pueden
usar el mismo puerto serie a la vez.

## Traslado a otro ordenador {#other-system}

1. Instala Paxon NT en el ordenador antiguo e inícialo una vez, para que tome los datos de Paxon 3.
2. Haz con **Archivo › Copia de seguridad** una copia que incluya las contraseñas.
3. Restáurala en el ordenador nuevo, véase [Copia de seguridad y traslado](page:backup).

Comprueba después los puertos serie en **Herramientas › Configuración › Dispositivos**: en Linux, `COM3` pasa a ser, por ejemplo,
`/dev/ttyUSB0`.

Si Paxon NT no funciona en el ordenador antiguo, exporta con `regedit` la clave `HKEY_CURRENT_USER\Software\Ulf Haueisen\Paxon` como
`paxon3.reg` e impórtala en el ordenador nuevo con `paxon --import-reg paxon3.reg`, en Windows con la ruta completa
`"C:\Program Files\Paxon\paxon.exe"`. Esta exportación no contiene la base de datos de estaciones.

## Diferencias {#different}

| Paxon 3 | Paxon NT |
|---|---|
| solo Windows | Linux, macOS y Windows |
| tarjeta de sonido solo con un programa adicional | [soundmodem](page:soundmodem) integrado con FX.25 e IL2P |
| configuración en el registro de Windows | archivos TOML, véase [Carpetas y archivos](page:reference#files) |
| fuente de mapa de bits en tamaños fijos | fuente escalable del 75 al 300 %; la de mapa de bits sigue disponible |
| Windows-1252 | además UTF-8, ajustable en cada conexión |

También son nuevos la [lista de estaciones escuchadas](page:heard-follow), el seguimiento de conexiones ajenas,
[Baliza y APRS](page:beacon-aprs), el [inspector de enlace](page:ax25#inspector), la reducción de imágenes al
[enviarlas](page:send-files) y YAPP.

::: tip
Para tener la fuente de mapa de bits de Paxon 3, desmarca **Fuente moderna** en **Herramientas › Configuración › Pantalla**.
:::
