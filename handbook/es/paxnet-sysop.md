El sysop cambia los ajustes del nodo en el prompt, también por radio. Los comandos corresponden en gran parte a los de FlexNet.

## Contraseña {#password}

Introduce en **Herramientas › PaxNet** una **Contraseña de sysop** de al menos 20 caracteres, mejor más de 40 aleatorios. Una más corta
desactiva el acceso desde fuera. Por radio no se puede cambiar.

## Inicio de sesión {#login}

```
=>sysop
DB0XYZ> 6 9 7 23 16
```

Los números son posiciones de la contraseña, contadas desde 1. La respuesta contiene los caracteres de esas posiciones, en ese orden y sin
espacios; delante y detrás puede haber cualquier texto, y la línea puede tener 80 caracteres como máximo. Si se acierta, el nodo responde
`*** ok`; si se falla, solo aparece el prompt. `MODE` muestra si el inicio de sesión sigue siendo válido.

Paxon responde al desafío por sí mismo si para la estación hay una contraseña de tipo **Sysop** con el método `BayCom`; véase
[Contraseñas](page:passwords).

Tras tres respuestas erróneas, la estación queda bloqueada 60 minutos en ese puerto. `*** not possible` significa bloqueo o falta de
contraseña. La sesión vale hasta el final de la conexión.

::: warning
Todo lo que se transmite lo pueden leer otros. Cada inicio de sesión revela cinco caracteres de la contraseña, y los indicativos de origen se
pueden falsificar. Después, todo lo que llega por esta conexión se toma como del sysop: quien transmita con el mismo indicativo puede colar
comandos. Usa una contraseña larga y aleatoria solo para este nodo y cámbiala después de muchos inicios de sesión.
:::

## Operador ante el ordenador {#local}

Por el canal «PaxNet» del diálogo **Conectar** y con `paxon-core --node` eres sysop sin contraseña. Aquí los cambios valen de inmediato y sin
confirmación.

## Comandos {#commands}

| Comando | Efecto |
|---|---|
| `MY DB0XYZ 0 9` | indicativo y rango de SSID |
| `L 2 DB0ABC` | introduce un vecino, con la línea como en la página [Vecinos](page:paxnet-neighbours#add) |
| `L - 2 DB0ABC` | quita un vecino |
| `MODE` | puertos con propiedades y TXDELAY |
| `MODE 1 +mk` | fija de nuevo las propiedades del puerto 1; lo que no se nombra queda desactivado |
| `P N 2 5` | el puerto 5 recibe el número 2 |
| `P I 30` | minutos hasta desconectar a los usuarios inactivos, como `SET TIMEOUT` |
| `P T 25 1` | TXDELAY del puerto 1, en 10 ms |
| `SET ALIAS GIESS` | alias en NET/ROM |
| `SET HORIZON 3000` | horizonte; igual con `NODES`, `CONNECTS`, `TIMEOUT` |
| `READ I` | muestra un texto o una lista |
| `WRITE I` | sustituye un texto o una lista |
| `KILL 12` | corta una conexión, con el número de `USERS` |
| `RESET 2 DB0ABC` | restablece el enlace con el vecino |
| `COMMIT` | confirma los cambios a prueba (hasta 4.0.4073 `OK`) |

Tras iniciar sesión, `H` muestra también estos comandos.

Caracteres de `MODE`: `+` PaxNet activado en el puerto, `-` desactivado, `a` encontrar por sí mismo vecinos FlexNet, `m` maestro DAMA, `n`
`NODES`, `k` solo nodos, `p` reservado a PaxNet.

::: since 4.0.4066
En los canales con la propiedad [solo acceso](page:paxnet-ports#access) solo valen `+` y `-`.
:::

Tras `P T`, el puerto se reinicia; sus conexiones terminan.

Un puerto por el que estás conectado no se reinicia ni desaparece hasta 10 segundos después de la respuesta, para que aún te llegue;
cualquier otro, enseguida (hasta la 4.0.4074, todo puerto en marcha a los 20 segundos). Si llegas por NET/ROM, espera todo puerto en marcha.

::: since 4.0.4060
| Comando | Efecto |
|---|---|
| `MONITOR` | muestra las tramas de todos los puertos hasta una línea vacía |
| `MONITOR 1 DL*` | solo el puerto 1 y los indicativos que coinciden con el patrón; también se admiten varios puertos |

`TRACE` hace lo mismo. El nodo no muestra las tramas de tu propia conexión ni las de las conexiones de otros sysops que también usan
`MONITOR`, incluso en otro nodo de la frecuencia, porque cada línea provocaría otras nuevas. Por NET/ROM no ves los enlaces entre nodos
NET/ROM. Si el enlace no da abasto, se omiten líneas: `*** 12 frames lost`.
:::

::: since 4.0.4065
| Comando | Efecto |
|---|---|
| `PING 1:DB0ABC` | cinco tramas TEST a una estación y el tiempo de las respuestas en ms, hasta que se introduce una línea; sin puerto, el nodo elige el camino como con `CONNECT` |
| `CAL 2 5` | el puerto 2 transmite durante 5 minutos una señal de prueba para ajustar la desviación; sin número, un minuto; como máximo 60; `CAL 2 0` la termina |
| `TALK * Reinicio a las 20 h` | envía una línea a todos los que están en el prompt y en el convers |
| `STAT R` | pone a cero los contadores de `STAT` y `PARMS`; `STAT` muestra después desde cuándo cuentan |
| `P P 63 1` | persistencia del puerto 1, de 0 a 255 |
| `P W 10 1` | slottime del puerto 1, en 10 ms |
| `RESET 2` | cierra el puerto 2 y lo abre de nuevo, por ejemplo si el TNC se ha bloqueado |
| `MODE` | muestra también la persistencia, el slottime y el estado: `ok`, `starting`, `down` con la duración del fallo o el tiempo hasta el reinicio |

`CAL` está disponible con 6PACK, SRP, PR430 y el soundmodem, que transmite `Mark` y `Space` alternados, véase
[Calibrar](page:devices#calibrate). Mientras tanto, las conexiones del puerto quedan en espera, también la tuya.

Lo dicho de `P T` vale también para `P P` y `P W`. También `RESET 2` termina las conexiones del puerto. Si ese puerto es tu único acceso al
nodo, un reinicio fallido te deja fuera.
:::

::: since 4.0.4074
`P T`, `P P` y `P W` surten efecto enseguida y sin reinicio; las conexiones se conservan. Solo un módem AATiS y un TNC con IPKISS se
reinician.

| Comando | Efecto |
|---|---|
| `ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 DB0ABC` | puerto 16 por AXUDP a esta dirección: puerto UDP propio 1234, allí 2345, nombre DB0ABC |
| `ATTACH 17 AXIP node.example.org` | puerto 17 por AXIP |
| `ATTACH 18 IPKISS 192.0.2.9` | puerto 18 por IPKISS a un TNC; seguido de `AXIP`: directamente sobre IP, de `NOCRC`: el TNC no envía suma de comprobación |
| `ATTACH 3 6PACK /dev/ttyUSB0 38400 K1 2m` | puerto 3 con un TNC 6PACK en este puerto serie: 38400 baudios, TNC 1 del anillo, nombre 2m |
| `ATTACH 4 KISS COM3 9600` | puerto 4 con un TNC KISS |
| `ATTACH 5 DIREWOLF localhost` | puerto 5 por Direwolf en el mismo ordenador |
| `ATTACH` | los puertos que `ATTACH` puede crear, cada uno como línea para escribir |
| `ATTACH ?` | puertos serie del ordenador y los puertos que los usan |
| `DETACH 16` | elimina el puerto 16 |

| Dispositivo | Opciones tras el puerto serie o la dirección |
|---|---|
| `6PACK`, `SRP` | velocidad, `K`: número del TNC en el anillo |
| `KISS` | velocidad, `K`: puerto KISS, `SMACK`, `RMNC` o `NOCRC`: suma de comprobación |
| `TNC7MULTI` | velocidad, `R`: velocidad en el canal |
| `PR430` | ninguna |
| `AATIS` | en lugar del puerto serie `AS296` o `AS607`, puede omitirse; velocidad en el canal |
| `DIREWOLF`, `AGWPE` | `D`: puerto TCP, `K`: canal de radio |

Las opciones y el nombre pueden omitirse; los puertos UDP son entonces 10093 con AXUDP y 93 con IPKISS. Si el número ya está ocupado, el
puerto recibe los valores nuevos y conserva los que no se nombran, su número y sus vecinos. Un puerto nuevo funciona enseguida. Uno en
marcha se reinicia o desaparece; sus conexiones se cortan. Por radio, ambos comandos están primero [a prueba](page:paxnet-sysop#trial).
Después de `DETACH` los vecinos siguen anotados para el número; `L -` los elimina.

En Linux el servicio necesita [permisos](page:paxnet-headless#rights) para AXIP e IPKISS, que solo se conceden en el ordenador. Configúralos
antes del primer `ATTACH`: sin ellos el puerto queda anotado, pero no funciona, y `MODE` muestra `down`.

Otro TNC del mismo anillo, u otro puerto KISS del mismo TNC, toma la velocidad y los demás valores del primero. TXDELAY, persistencia y
slottime se ajustan con `P T`, `P P` y `P W`. El soundmodem, los TNC en modo host, los módems PACTOR, FlexNet y AXUDP para usuarios se
configuran en el ordenador.
:::

## Textos y listas {#texts}

| Letra | Contenido |
|---|---|
| `C` | saludo |
| `I`, `A`, `H` | respuestas a `INFO`, `AKTUELL`, `HELP` |
| `B` | balizas |
| `S` | caminos de búsqueda para `FIND` |
| `T` | canales en un mismo transmisor |
| `V` | socios del convers |
| `X` | lista de bloqueo |

::: since 4.0.4060
`M` corresponde a los [comandos propios](page:paxnet-setup#commands) del nodo. Sus cambios valen de inmediato.
:::

::: since 4.0.4069
`R` contiene los tablones de la [BBS](page:paxnet-mailbox#setup), uno por línea como `nombre [días] [S] descripción`. Los cambios valen de
inmediato.
:::

`WRITE` admite líneas hasta que llega `/EX`. `/AB` descarta la entrada. Un texto puede tener 8000 caracteres.

## Cambios a prueba {#trial}

Lo que podría dejar fuera al sysop vale por radio primero durante 10 minutos:

```
=>l 1 db0def >
*** ok, on trial for 10 min: reconnect and enter SYSOP and COMMIT to keep it
```

1. Desconecta y vuelve a conectar con el nodo.
2. Inicia sesión con `SYSOP`.
3. Introduce `COMMIT` (hasta 4.0.4073 `OK`); la respuesta es `*** kept`.

Sin `COMMIT`, PaxNet restaura el estado anterior al acabar el plazo. `SET TIMEOUT`, los textos, las balizas, los caminos de búsqueda y los socios
de convers valen de inmediato.

::: since 4.0.4074
| Comando | Efecto |
|---|---|
| `PENDING` | muestra los cambios a prueba como líneas para escribir, con el indicativo del sysop, y el tiempo restante |
| `ROLLBACK` | restaura de inmediato el estado anterior, también sin una nueva conexión |

Si para `ROLLBACK` tiene que reiniciarse o desaparecer el puerto por el que estás conectado, ocurre a los 10 s; hasta entonces PaxNet no
admite cambios a prueba.
:::

## Registro {#log}

Los inicios de sesión y los cambios figuran con el indicativo en el registro `paxon-core.log`.
