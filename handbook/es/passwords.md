Las BBS y los digipeaters autentican a usuarios y sysops con métodos de desafío y respuesta, para que la contraseña nunca vaya por radio
en texto claro. Paxon calcula la respuesta a partir de la contraseña guardada.

## Proceso {#how}

Tras un comando como `priv` o `sys`, la estación remota envía un desafío, aquí según BayCom:

```
DB0ABC> 3 7 1 12 5
```

Se piden los caracteres de las posiciones 3, 7, 1, 12 y 5 de la contraseña. Paxon los envía de inmediato, dentro de una línea de
caracteres aleatorios.

## Introducir una contraseña {#add}

1. Elige la estación remota en **Herramientas › Estaciones**.
2. En la página **Contraseñas**, haz clic en **Añadir**.
3. Elige el indicativo propio. El SSID no se tiene en cuenta.
4. Elige **Tipo** y **Método**.
5. Introduce la contraseña; las mayúsculas, las minúsculas y los espacios son significativos.

![Una contraseña para DB0XYZ](scene:station-password)

**Tipo**
:   **Usuario** para entrar como usuario, **Sysop** para entrar como operador. Si solo hay un tipo introducido, la contraseña vale para
    ambos.

**Método**
:   Lo determina la estación remota:

| Método | Desafío |
|---|---|
| `BayCom` | cinco posiciones de la contraseña |
| `MD5` | cadena entre corchetes: `[1234567890]`; la respuesta es el hash MD5 de la cadena y la contraseña |
| `DieBox` | fecha y hora del último inicio de sesión; la contraseña es una tabla de 1620 caracteres |

::: since 4.0.4067
El método `Winlink` es el inicio de sesión en modo terminal en una pasarela RMS. Tras `login`, la pasarela envía tres posiciones de la
contraseña, cada una como un dígito:

```
Login [718]:
```

Paxon responde con los caracteres de las posiciones 7, 1 y 8 y tres caracteres aleatorios, todos en orden aleatorio. Introduce la
contraseña de la cuenta de Winlink en cada pasarela que uses; el **Tipo** no importa.

La línea `;PQ:` del saludo de la pasarela va dirigida a programas de correo como Winlink Express. Paxon no la responde.
:::

## Margen de respuesta {#when}

Paxon solo responde en las primeras 20 líneas tras conectar y en las tres líneas siguientes a un comando propio: `sys`, `sysop`, `priv`,
`pw`, `password`, `passwd`, `login` o `//sys`. Así, una estación remota no puede pedir respuestas en cualquier momento.

## Solución de problemas {#trouble}

Paxon no responde
:   La contraseña debe estar en el indicativo de la estación remota que muestra la barra de estado y para el indicativo propio que estés
    usando.

La estación remota la rechaza
:   Comprueba el método y la grafía exacta de la contraseña.

::: warning
Las contraseñas están sin cifrar en la base de datos de estaciones. No des este archivo a nadie. En una
[copia de seguridad](page:backup) solo se incluyen si lo pides, y cifradas.
:::
