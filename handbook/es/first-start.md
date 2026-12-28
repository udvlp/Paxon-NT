En el primer inicio se eligen el idioma y la búsqueda de actualizaciones; después, el indicativo y al menos un
[dispositivo](page:choose-device).

## Idioma {#language}

Paxon toma el idioma del sistema si es alemán o inglés; si no, pregunta por uno de siete: alemán, español, francés, inglés, italiano,
neerlandés y portugués. Se puede cambiar en **Herramientas › Idioma**, sin reiniciar. Paxon lo usa también para
sus textos a las estaciones, por ejemplo las respuestas a los [comandos remotos](page:remote-commands); la
[base de datos de estaciones](page:stations#general) fija otro para estaciones concretas.
En Linux, la configuración regional `C` cuenta como inglés, también si no hay ninguna definida.

## Búsqueda de nuevas versiones {#consent}

Con tu consentimiento, Paxon consulta en GitHub la última versión en cada inicio y después cada hora. Solo se transmiten la dirección IP
y la versión del programa. Sin consentimiento, Paxon solo pregunta cuando eliges **Info › Buscar actualizaciones**; se puede cambiar en
**Herramientas › Configuración › Avanzado**.

::: since 4.0.4066
La pregunta aparece en el primer inicio en una franja sobre la consola, hasta que la respondes con **Sí** o **No**.

![La pregunta sobre el consentimiento](scene:update-question)
:::

## Indicativos propios {#callsign}

1. Elige **Herramientas › Configuración**, página **General**.
2. En **Indicativos propios**, haz clic en **Añadir**.
3. Escribe en **Indicativo** el indicativo sin SSID, por ejemplo `DL1ABC`.
4. Marca en **SSIDs** los SSID que Paxon puede usar.
5. Confirma con **OK** y después confirma también la configuración.

![El indicativo propio con tres SSID](scene:own-callsign)

Paxon llama con estos indicativos y acepta las conexiones dirigidas a ellos.

## SSID {#ssid}

El SSID (0 a 15) forma parte de la dirección AX.25 y distingue varias estaciones con un mismo indicativo. `DL1ABC` y `DL1ABC-0` son la
misma dirección.

Una conexión queda determinada por el canal de radio y los indicativos de origen y destino. Por eso, para varias conexiones simultáneas
con la misma estación remota hacen falta distintos SSID propios. Si en el mismo canal funcionan otros programas con tu indicativo, por
ejemplo para APRS, también ellos necesitan un SSID propio.
