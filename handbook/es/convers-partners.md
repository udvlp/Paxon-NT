Un socio es el servidor de convers de otro nodo. Por el enlace, ambos servidores intercambian participantes, temas y textos de todos los
canales.

![Tres servidores enlazados y una segunda ruta que formaría un bucle](drawing:convers)

## Introducir socios {#add}

Acuerda el enlace con el operador del otro lado e introdúcelo en **Herramientas › PaxNet**, en la página **Convers**, con una línea por socio:

![Dos socios, uno por AX.25 y otro por TCP](scene:convers-partners)

| Línea | Enlace |
|---|---|
| `DB0ABC` | por AX.25, PaxNet elige la ruta como en una conexión |
| `2:DB0NET DB0DIG` | en el puerto 2 a través del digipeater DB0DIG |
| `convers.example.org:3600` | por TCP; sin indicar el puerto, 3600 |

El sysop también introduce socios desde el convers: `/links + 2:DB0ABC` y `/links - DB0ABC`.

## Indicativo del enlace {#call}

Entre vecinos directos ya existe la conexión de FlexNet o NET/ROM. Para el convers hace falta una segunda pareja de indicativos: PaxNet usa el
SSID libre más alto de su rango. Por eso, **SSID de** y **a** deben abarcar al menos dos SSID. El otro lado ve la conexión desde este
indicativo.

## El otro lado {#other-side}

| Software | Entrada |
|---|---|
| PaxNet | DB0XYZ como socio; ambos lados llaman, el segundo enlace se suprime |
| (X)NET | DB0XYZ como enlace en el servidor de convers; probado por AX.25 en ambos sentidos |
| conversd | servidor `db0xyz` como enlace permitido; probado por TCP |

Por TCP, la conexión la establece siempre PaxNet, que no acepta ninguna. Por eso, dos nodos con PaxNet se enlazan por AX.25, por ejemplo en un
enlace AXUDP. El nombre del servidor es el indicativo en minúsculas.

## Estructura de la red {#topology}

Entre dos servidores solo puede haber una ruta. Si PaxNet detecta un bucle, corta el enlace y no vuelve a intentarlo hasta pasados 30 minutos.
Por eso no se puede introducir una ruta de reserva en paralelo; en caso de avería, cambia la línea.

## Comportamiento {#behaviour}

- PaxNet llama a un socio 15 segundos después del inicio; con AX.25, uno de los dos lados espera 75 segundos para que las conexiones no se
  crucen.
- Tras un fallo, el siguiente intento llega a los 75 segundos; el intervalo se duplica hasta una hora.
- Los socios están permitidos con independencia de **Los usuarios pueden conectar**.
- Los enlaces por TCP se establecen de nuevo tras un reinicio.

## Solución de problemas {#trouble}

`/links` muestra el estado de los enlaces y, al sysop, también los socios sin enlace.

El enlace no se establece
:   Comprueba la ruta con una conexión desde el prompt hasta el socio. Por TCP, es posible que el otro lado rechace un servidor desconocido.

El socio aparece como usuario en el prompt
:   Falta la entrada en uno de los lados.

No hay enlace con un vecino directo
:   PaxNet tiene un solo SSID, o todos los demás están ocupados con `LOCAL`.

El enlace se corta al poco tiempo y después hay 30 minutos de pausa
:   Existe una segunda ruta al mismo servidor. `/hosts db0abc` la muestra.
