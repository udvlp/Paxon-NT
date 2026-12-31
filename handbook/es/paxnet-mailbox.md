::: since 4.0.4069
PaxNet tiene una BBS propia. Es local: los mensajes se quedan en el nodo, no hay store and forward. Se maneja como DieBox y sus textos están
en inglés. También se puede [conectar](page:paxnet-local) otra BBS, incluso además de esta.
:::

## Acceso {#enter}

`MAILBOX` en el prompt del nodo lleva a la BBS, abreviado `M` o `MAIL`, y `BBS` también. Si tiene un SSID propio, basta con conectar a él, en el prompt `C -7`.

```
=>mail

DB0XYZ Mailbox  Logins: 12
Hello Tom, last login 28.12.26 19:40
1 new message for you, 1 on boards

() DL1ABC de DB0XYZ>c

    #  Call   File    Nr. Date     @MBX   Bytes #LT Title
    1  DL2XYZ > ALL.....1 30.12.26 DB0XYZ  1204 090 Antena nueva
    2  DL2XYZ > DL1ABC..4 30.12.26 DB0XYZ   412 180 Encuentro el viernes

() DL1ABC de DB0XYZ>r dl1abc 4
```

Si hay correo esperando, el nodo lo avisa al conectar y, mientras estés en el prompt, con cada mensaje nuevo:
`*** 1 new message for you, MAIL shows it`

- Basta con la primera letra de un comando; `;` separa varios comandos en una línea.
- Una línea vacía interrumpe una salida larga.
- Paxon reconoce las listas: en ellas se pueden [marcar](page:mailbox#mark) mensajes.

## Leer {#read}

| Comando | Efecto |
|---|---|
| `CHECK` | lo nuevo desde el último `QUIT`, primero lo más reciente |
| `C 10`, `C 2-`, `C 3-7` | contado desde el mensaje más reciente, 50 líneas como máximo |
| `C < antena` | con este texto en el remitente, el tablón o el título |
| `LIST` | mensajes para ti o del tablón actual |
| `L ALL 20-` | tablón ALL desde el número 20 |
| `L ALL < texto` | con este texto en el remitente o el título; `L ALL + < texto` busca en los propios mensajes |
| `READ` | todos los mensajes para ti o del tablón actual |
| `R ALL 12` | número 12 del tablón ALL; con `+` detrás, con todos los datos; con `&2000`, desde el byte 2000 |
| `DIR` | tablones con la duración en días; `DIR ALL` muestra el número de mensajes, `DIR INFO` las descripciones |

`LIST`, `READ` y `ERASE` convierten el tablón indicado en el actual; aparece entonces entre paréntesis en el prompt, y basta con `R 3-5`. Los
rangos son `7`, `3-9`, `20-` y `-5`.

## Escribir {#send}

| Comando | Efecto |
|---|---|
| `S DL1ABC Encuentro el viernes` | `SEND`: mensaje personal a DL1ABC |
| `S ALL Antena nueva` | mensaje para todos en el tablón ALL |
| `S ALL #7 Fieldday` | lo mismo, durante 7 días como máximo |
| `REPLY` | respuesta al remitente del último mensaje leído; `REP ALL 12` responde a ese |
| `ERASE` | borra todos los mensajes para ti o los tuyos del tablón actual; `E ALL 12`, solo ese |
| `UNERASE` | recupera lo que has borrado desde la última limpieza |
| `T ALL 12 > VENTA` | `TRANSFER`: mueve un mensaje tuyo a otro tablón o a un indicativo |

Sin título, la BBS lo pide. El texto termina con Ctrl+Z o con una línea que solo contiene `***END`. No está guardado hasta que la BBS lo
confirma: `Message stored: DL1ABC 4, 412 bytes.` Si la conexión se corta antes, el mensaje se pierde.

En lugar del texto, la BBS acepta un archivo con AutoBIN y lo entrega igual al leerlo, véase [Enviar archivos](page:send-files). `7Plus` va
como texto normal.

::: warning
En la BBS, un mensaje personal solo lo ven el remitente, el destinatario y el sysop. Por radio sale en claro, y nadie comprueba los
indicativos: nada confidencial debe ir ahí.
:::

## Otros comandos {#others}

| Comando | Efecto |
|---|---|
| `NAME Tom` | nombre para el saludo |
| `USERS` | estaciones en la BBS; `U DL2XYZ` muestra la última visita |
| `MSG DL2XYZ Hola` | una línea a una estación que está en la BBS o en el prompt del nodo |
| `INFO` | texto del operador |
| `HELP` | lista de los comandos; `H READ` explica uno |
| `QUIT` | sale de la BBS; todo cuenta como visto |
| `BYE` | también sale, pero lo nuevo sigue siendo nuevo |

Tras conectar al SSID de la BBS, `QUIT` y `BYE` desconectan; si no, devuelven al prompt del nodo.

::: since 4.0.4070
| Comando | Efecto |
|---|---|
| `USERS *` | todas las conexiones del nodo, como `USERS` en su prompt |
| `VERSION` | versión del nodo |
| `CONVERS 7` | sale de la BBS como `QUIT` y pasa al [convers](page:convers), aquí al canal 7 |
| `WIDTH 60` | columnas de tu pantalla: las listas se recortan a ellas |
| `CHARSET utf8` | juego de caracteres de tu pantalla, para las líneas de `MSG`; los mensajes quedan como se escribieron |

Estas palabras solo valen escritas enteras, igual que `EXIT` como `QUIT`, `TALK` como `MSG` y `WHO` como `USERS`; una `/` delante no
estorba. `WIDTH` y `CHARSET` valen para [todo el nodo](page:paxnet-visitor#others). El número puede seguir directamente a la letra:
`R12`, `L5-9`, `E3`.

La BBS responde con la forma del [prompt](page:paxnet-visitor#prompt). `HELP` y la respuesta a una línea vacía muestran qué letras de un
comando bastan.
:::

## Configurar {#setup}

1. Elige **Herramientas › PaxNet** y la página **BBS**.
2. Marca **Activar la BBS**.
3. Introduce los tablones.
4. Haz clic en **Aceptar**.

![La página «BBS» con tres tablones](scene:mailbox-settings)

Cada línea es un tablón, `nombre [días] [S] descripción`:

| Línea | Efecto |
|---|---|
| `ALL 90 Todo para todos` | los mensajes se quedan 90 días, que es también el valor por defecto |
| `SYSOP 0 S Del sysop` | se quedan sin límite, y solo escribe el sysop |

El nombre tiene como máximo 8 letras, cifras, `-` y `_`, y no puede ser un indicativo. Los usuarios no crean tablones.

| Ajuste | Significado |
|---|---|
| **SSID propio** | SSID del rango de PaxNet que lleva directamente a la BBS; el primero se queda en el nodo. Una estación con `LOCAL` bajo el mismo SSID tiene prioridad |
| **Guardar los leídos**, **Guardar los no leídos** | días que se quedan los mensajes personales, 0 = sin límite |
| **Tamaño de un mensaje** | en kB, de 1 a 1000 |
| **Mensajes por estación y día** | lo que una estación puede escribir en 24 horas, 0 = sin límite |
| **Tamaño total** | en MB; una vez alcanzado, la BBS no acepta nada más |

PaxNet elimina cada día, después de las 4, lo caducado y lo borrado. El número de mensajes figura en el
[estado de PaxNet](page:paxnet-operation#status). Una [baliza](page:beacon-aprs#variables) con la variable `%M` nombra las estaciones que tienen
correo.

## Sysop {#sysop}

Quien ha iniciado sesión en el nodo como [sysop](page:paxnet-sysop) lo es también en la BBS; allí `SYSOP` sirve igualmente. El sysop lee y
borra todo.

| Comando | Efecto |
|---|---|
| `D USER` | usuarios de la BBS |
| `SETL ALL 3-5 #30` | `SETLIFETIME`: estos mensajes se quedan 30 días, con `#0` sin límite |
| `KILL DL1ABC` | elimina una estación con todos los mensajes de ella y para ella |

Los tablones se modifican en el prompt del nodo con `READ R` y `WRITE R`.

## Solución de problemas {#trouble}

`*** no such board`
:   Ese tablón no existe. `DIR` muestra los que hay.

`*** a local mailbox: nothing goes on to`
:   Detrás del destinatario hay `@` con otra BBS. Allí no se reenvía nada, y no se ha guardado nada.

`*** the mailbox is full`
:   Se ha alcanzado **Tamaño total**.

La conexión al SSID de la BBS lleva al prompt
:   La BBS está desactivada, o en **SSID propio** figura otro.
