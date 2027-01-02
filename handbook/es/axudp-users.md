El acceso de usuarios AXUDP acepta estaciones de cualquier dirección sin que estén introducidas: para un digipeater al que los usuarios
llegan por Internet o HAMNET. Un enlace con una estación remota fija es, en cambio, un dispositivo [AXUDP](page:axudp).

## Estaciones remotas adecuadas {#hardware}

Cualquier programa que transmita AXUDP con suma de comprobación (FCS) y reciba las respuestas en el mismo puerto UDP, por ejemplo:

| Software de la estación remota | Qué introducir allí |
|---|---|
| Paxon NT | un dispositivo [AXUDP](page:axudp) con la dirección y el puerto UDP del acceso, con keepalive |

Hasta ahora el acceso solo se ha probado con Paxon NT.

## Requisitos {#needs}

- una dirección fija o un nombre DNS dinámico,
- en el router, una redirección del puerto UDP local al ordenador y, además, permitirlo en el cortafuegos de este.

Los usuarios no necesitan ninguna de las dos cosas: las respuestas van a la dirección y al puerto de los que vino su última trama, y así
pasan por su router.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `AXUDP acceso de usuarios`.
2. El puerto local sigue siendo 10093 si no se ha acordado otra cosa.
3. Haz clic en **OK** y después en **Aplicar**.
4. Comunica a los usuarios la dirección, el puerto UDP y el indicativo del digipeater.

Es posible un acceso de usuarios por puerto UDP local. Los dispositivos AXUDP con estación remota fija pueden usar el mismo puerto: lo que
llega de una de sus direcciones va a su dispositivo, todo lo demás al acceso de usuarios.

## Ajustes {#settings}

| Ajuste | Significado |
|---|---|
| **Puerto UDP local** | puerto de recepción, que los usuarios introducen como puerto de destino |
| **Pasar las tramas entre estas estaciones también directamente** | las tramas para un indicativo conocido van además sin rodeos a su estación; sin este ajuste, los usuarios solo oyen al digipeater |

::: since 4.0.4074
Las estaciones también pueden iniciar sesión allí con indicativo y contraseña: [Inicio de sesión en el acceso de usuarios AXUDP](page:paxnet-ports#login).
:::

## Asignación de los indicativos {#calls}

Para cada indicativo con su SSID, Paxon recuerda la dirección y el puerto de la última trama. Cuenta la estación que la ha transmitido: el
último digipeater con el bit H activado, si no, el origen.

| Trama | Va a |
|---|---|
| para un indicativo conocido | su última dirección |
| SSID desconocido | todas las estaciones del mismo indicativo con otro SSID |
| trama UI para un indicativo desconocido, por ejemplo una baliza | todas las estaciones con señales de vida en los últimos 15 minutos |
| otra trama para un indicativo desconocido | nadie |

- Todo datagrama es una señal de vida, también un keepalive vacío.
- Tras 24 horas sin señales de vida, una estación se olvida. La asignación se conserva tras un reinicio.
- Se guardan como máximo 1000 estaciones, 32 por dirección IP; a partir de ahí desaparecen las que llevan más tiempo calladas.
- Durante una conexión, un indicativo solo cambia de dirección cuando la antigua lleva 60 segundos callada.

## Solución de problemas {#trouble}

**Listo**, pero ninguna estación conocida
:   No llega nada: comprueba la redirección del puerto, el cortafuegos y los datos introducidos por los usuarios.

Una conexión a un usuario queda sin respuesta
:   Un usuario solo se conoce por una trama propia, por ejemplo una conexión o una baliza. Sin keepalive, su router vuelve a cerrar el
    camino al poco tiempo.

«otro dispositivo ya es allí el acceso de usuarios»
:   Dos accesos de usuarios tienen el mismo puerto UDP local.

::: warning
AXUDP no tiene autenticación. Sin inicio de sesión, cualquiera en el acceso de usuarios puede transmitir con cualquier indicativo y recibir sus tramas. No
concedas allí derechos solo por el indicativo.
:::
