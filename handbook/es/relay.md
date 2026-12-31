Un *relé* conecta ordenadores que no pueden llegar directamente uno al otro, por ejemplo detrás de NAT, CGNAT o en una red móvil. Tanto el
ordenador de radio como el portátil establecen una conexión saliente con el relé; no hacen falta redirección de puertos, DNS dinámico ni
VPN. En una misma red basta el [camino directo](page:lan).

![El ordenador de radio y el portátil se conectan al relé con conexiones salientes](drawing:relay)

## Requisitos {#needs}

- Paxon está en marcha en el ordenador de radio; véase [Funcionamiento sin ventana](page:without-window).
- Ambas redes permiten HTTPS saliente (puerto TCP 443).
- El core solo se conecta al relé si se ha activado expresamente.

## Configurar el ordenador de radio {#radio-computer}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Accesible desde otros ordenadores**.
2. Activa en la página **Acceso** la opción **También por Internet (relé)** y haz clic en **Aplicar**.
3. Espera a que aparezca «Conectado al relé» con el *ID de relé*.
4. Haz clic en **Permitir un ordenador**, pon un nombre y haz clic en **Permitir**.
5. Pasa la línea de acceso al portátil.

![La página «Acceso» con el relé activado](scene:relay)

Por defecto está puesto el relé público `wss://relay.paxon.app`. Otra dirección, por ejemplo la de un [relé propio](page:own-relay), se
introduce tras hacer clic en **Más**.

::: tip
Activa el relé antes de permitir el ordenador. La línea de acceso contiene entonces el relé y el ID; en un acceso dado antes faltan.
:::

## Configurar el portátil {#laptop}

1. Haz clic a la derecha de la barra de menús en el nombre del ordenador y elige **Añadir otro ordenador**.
2. Pega la línea de acceso o elige con **Imagen QR** una imagen del código.
3. Pon un nombre corto y haz clic en **Aceptar**.

Si el portátil está a veces en la misma red, introduce además la dirección local en **A mano**. Paxon prueba primero la dirección y después
el relé.

En un acceso anterior a la activación, **Relé** e **ID de relé** también se pueden completar en **A mano**; véase
[Cambiar un acceso](page:manage-access#change).

Sin instalar nada en el portátil basta un navegador; véase [La ventana en el navegador](page:browser).

## Privacidad {#privacy}

La conexión está cifrada entre la ventana y el core. El relé no conoce ninguna clave y no puede leer ni indicativos ni textos ni archivos.
Trata estos datos:

- las direcciones IP de ambos ordenadores,
- el ID de relé,
- conexión y desconexión, comienzo y duración de las sesiones y la cantidad de datos,
- el nombre y la versión de los programas de ambos lados y si proceden de una versión publicada de Paxon.

Quien conozca el ID de relé puede averiguar si el core está conectado, pero no llegar a él sin una clave. Los detalles sobre el relé
público están en su [política de privacidad](https://paxon.app/es/privacidad.html#relay).

## Límites del relé público {#limits}

| Magnitud | Límite |
|---|---|
| Sesiones simultáneas por core | 8 |
| Velocidad por sesión y sentido | 256 kbit/s |
| Cantidad de datos por core y día (UTC) | 200 MB |

Para el tráfico de packet es suficiente; para transferir archivos grandes entre los ordenadores es preferible el camino directo.

## Solución de problemas {#trouble}

«No conectado al relé»
:   El mensaje indica el motivo. Comprueba el acceso a Internet, el DNS y la dirección del relé; empieza por `wss://`. El core vuelve a
    intentar la conexión por sí mismo.

«No se puede llegar al otro ordenador»
:   El ordenador de radio no está conectado al relé o está apagado. Sin un modo de segundo plano, Paxon termina allí con la última ventana.

«El ID de relé no es válido»
:   El ID tiene 26 caracteres. Cópialo del diálogo **Accesible desde otros ordenadores** del ordenador de radio.
