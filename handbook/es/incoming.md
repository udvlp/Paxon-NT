Paxon acepta conexiones a todos los indicativos propios. Esta página describe el proceso, el filtro por indicativo y el saludo.

## Proceso {#what-happens}

Una conexión entrante ocupa el siguiente canal libre. Paxon reproduce el sonido configurado, muestra una notificación si está en segundo
plano y envía el saludo.

Si no hay ningún canal libre, Paxon se lo comunica a quien llama y desconecta. Las conexiones salientes también necesitan un canal
libre; el número de canales se ajusta en **Herramientas › Configuración › General**.

## Aceptar, ignorar, rechazar {#firewall}

En la misma página, **Conexiones entrantes**, en la sección **Cortafuegos**, fija el comportamiento general:

![La página «General» de la configuración](scene:incoming)

| Ajuste | Comportamiento |
|---|---|
| **aceptar** | se acepta la conexión (valor por defecto) |
| **ignorar** | sin respuesta; a quien llama se le agota el tiempo de espera |
| **rechazar** | respuesta con `DM`; quien llama recibe «Ocupado» |

Solo se filtra por indicativo, con independencia del cortafuegos del sistema operativo.

## Excepciones para determinadas estaciones {#per-station}

Una entrada en la base de datos de estaciones tiene prioridad sobre el ajuste general.

1. En **Herramientas › Estaciones**, elige la estación o créala con **Añadir**.
2. Activa en la página **General** la opción **Cortafuegos**.
3. Elige debajo el comportamiento.

Una entrada sin SSID vale para todos los SSID que no tengan entrada propia. Así puedes, por ejemplo, rechazar en general y permitir el
acceso solo a determinadas estaciones.

## Saludo {#greeting}

El texto **Saludo** de **Herramientas › Configuración › Textos** se envía después de establecerse la conexión. `%n` representa el nombre
de la [base de datos de estaciones](page:stations) o, si no lo hay, el indicativo.

```
Hola %n, aquí Anna en Example Town, JO40. Llámame con //ring
```

**Saludo (ausente)** se envía mientras Paxon funciona en segundo plano y no hay conectada ninguna ventana, tampoco en otro ordenador, ni
ningún Paxon Remote. Si el texto está vacío, también entonces vale el saludo normal.

## Comandos remotos {#remote}

Con comandos como `//help` o `//ring`, quien llama puede pedir información o avisarte para que acudas al ordenador. Qué comandos están
permitidos se indica en [Comandos remotos](page:remote-commands).

::: tip
Un sonido propio para una estación determinada se ajusta en **Herramientas › Estaciones**, en la página **Sonidos**.
:::
