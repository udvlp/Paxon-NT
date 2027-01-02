El soundmodem modula y demodula por software a través de una tarjeta de sonido. HDLC, el acceso al canal y la capa 2 funcionan en Paxon;
no hace falta ni un TNC ni otro programa.

| Modo | Modulación | Uso |
|---|---|---|
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK según G3RUH | 70 cm |

::: since 4.0.4070
En HF se añade [Robust Packet](page:soundmodem#robust-packet) a 200 o 600 bit/s. Sustituye a AFSK a 300 bit/s: un soundmodem configurado así
sigue funcionando con R300.
:::

## Requisitos {#needs}

- *Transceptor con tarjeta de sonido USB*: cable USB.
- *Otros equipos de radio*: interfaz con tarjeta de sonido USB y circuito de PTT, por ejemplo Digirig o SignaLink USB, con el cable
  adecuado.

A 1200 bit/s bastan las tomas de altavoz y micrófono. 9600 bit/s exigen una toma de datos con acceso directo al discriminador y al
modulador, sin deénfasis ni preénfasis, y una tarjeta de sonido con una frecuencia de muestreo de al menos 38400 Hz.

![Audio en ambos sentidos y línea de PTT](drawing:sound-card)

## Dispositivos adecuados {#hardware}

| Dispositivo | **PTT** |
|---|---|
| Icom IC-705, IC-7300, IC-9700 | `CI-V` por el cable USB |
| Yaesu FT-991A, Kenwood TS-590SG y otros con tarjeta de sonido USB | `RTS` o `DTR`, según el ajuste del menú del transceptor |
| SignaLink USB | **ninguno** (VOX en la interfaz) |
| Digirig Mobile | `RTS` |
| AIOC para walkies de Baofeng, Quansheng y similares | `CM108` |
| Serie DRA y RA-35 de Masters Communications | `CM108` |

Los datos se basan en la documentación de los fabricantes; no todos los dispositivos se han probado con Paxon NT.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `Soundmodem`.
2. Elige en **Entrada (grabación)** y **Salida (reproducción)** la tarjeta de sonido de la interfaz, no el dispositivo predeterminado del
   sistema; de lo contrario se transmiten también los sonidos del sistema.
3. Elige el **Modo**.
4. Elige en **PTT** cómo se activa el transmisor.
5. Haz clic en **OK** y después en **Aplicar**.

![Las propiedades del soundmodem](scene:soundmodem)

## PTT {#ptt}

| **PTT** | Activación |
|---|---|
| **ninguno** | VOX en la interfaz o en el equipo de radio |
| `RTS`, `DTR` | línea de control de un puerto serie, elegido en **Puerto PTT** |
| `CM108` | pin GPIO de un chip de sonido USB de la familia CM108; lo habitual es **GPIO** 3 |
| `CI-V` | comando CAT a transceptores Icom; dirección y velocidad como estén ajustadas en el transceptor |

CI-V se ha probado con el IC-9700.

## Nivel de recepción {#receive-level}

La página **Recepción** de las propiedades muestra el nivel y las estadísticas del demodulador en marcha:

![La recepción tiene un buen nivel](scene:soundmodem-reception)

**Nivel de grabación** valora el nivel («demasiado bajo», «bueno», «saturado»); debajo se ve si el canal está libre u ocupado y cuántas
tramas se han recibido, cuántas ha corregido la FEC y cuántas están dañadas. La lista de dispositivos lo muestra en forma abreviada.

1. Abre del todo el squelch. Paxon obtiene la DCD del demodulador, no del squelch.
2. Ajusta el nivel de grabación de modo que **Última trama** muestre de -20 a -6 dB y **Nivel de grabación**, «bueno».

Si **Tramas dañadas** crece mucho en proporción a **Tramas recibidas**, la entrada está saturada, el nivel es demasiado bajo o la señal
es demasiado débil.

## Cascada {#waterfall}

::: since 4.0.4070
**Ver › Cascada** muestra el espectro de la grabación a lo largo del tiempo, diez líneas por segundo, la más reciente arriba:

![Paquetes de tres estaciones; la del medio está 90 Hz demasiado alta](scene:waterfall)

Las líneas discontinuas marcan el lugar de la señal: con Robust Packet, las dos portadoras exteriores (1290 y 1710 Hz); con AFSK, los dos
tonos. Sintoniza el transceptor de modo que los paquetes de la estación remota queden entre ellas. A 9600 bit/s no hay líneas.

Los colores se ajustan al ruido. Si la parte superior del espectro está siempre oscura, limita el filtro del transceptor.
:::

::: since 4.0.4071
Las transmisiones propias, también las señales de prueba, aparecen sobre un fondo uniformemente oscuro como una estación fuerte, sea cual
sea el nivel de transmisión: Paxon muestra lo que entrega a la tarjeta de sonido, no la señal del transmisor. Con **Dúplex completo**
sigue en su lugar la grabación.
:::

## Robust Packet {#robust-packet}

::: since 4.0.4070
Robust Packet (RPR) de SCS transmite AX.25 en HF en paquetes con corrección de errores propia: ocho portadoras de 50 Bd cada una entre 1290 y
1710 Hz, código convolucional y entrelazado sobre todo el paquete. Paxon decodifica los paquetes débiles de forma iterativa (turbo) y sigue
la fase de cada portadora a lo largo de todos los símbolos. Así, con ruido basta una relación señal/ruido de unos −8,5 dB (en 3 kHz) para
R300 y de −3 dB para R600. La capa 2 sigue siendo AX.25.

| **Modo** | Neto | Balizas, APRS y otras tramas UI |
|---|---|---|
| `Robust Packet R300` | 200 bit/s | salen con R300 |
| `Robust Packet R600` | 600 bit/s | salen con R600 |

- Siempre se reciben las dos velocidades.
- Las conexiones empiezan con R300. Después, cada estación recomienda a la otra en cada paquete la velocidad que permite su recepción; si
  falta una respuesta, se sigue con R300. Con ruido, Paxon recomienda R600 a partir de una relación señal/ruido de unos −1 dB.
- Las tramas de una conexión comparten un paquete: hasta ocho, con un máximo de 300 bytes en R300 y de 560 en R600.
- **Corrección de errores** y **Realce 2200 Hz** no se aplican aquí.
- Las dos estaciones usan la misma banda lateral, normalmente USB. El centro de la señal está 1500 Hz por encima de la frecuencia portadora
  indicada en la pantalla; el receptor compensa un error de frecuencia de hasta 180 Hz. Para sintonizar ayuda la
  [cascada](page:soundmodem#waterfall).
- La potencia media está 3,5 dB por debajo de la potencia de pico (PEP): 100 W PEP son 45 W de media. Elige un nivel en el que el ALC no
  actúe.

Un paquete dura hasta 13 segundos con R300. Reduce **Maxframe (1-7)** a 2 o 3 en la página [**AX.25**](page:ax25#page).

El procedimiento se ha probado en HF con WinRPR en el otro lado; con módems de SCS, aún no.
:::

## Nivel de transmisión y desviación {#transmit-level}

En FM, el nivel de transmisión determina la desviación. Valores orientativos son de 3 a 3,5 kHz con AFSK a 1200 bit/s en canalización de
25 kHz y unos 3 kHz a 9600 bit/s; en canalización de 12,5 kHz, menos en proporción. Una desviación excesiva lleva a la limitación en el
modulador y a distorsiones en la estación remota.

Si no puedes medirla, empieza con **Nivel de transmisión** 50 y reduce el nivel hasta que la estación remota confirme justo sin errores;
después sube un poco. En SSB en HF, el ALC no debe actuar.

El compresor, la reducción de ruido y las mejoras de sonido del equipo de radio y del sistema operativo deben estar desactivados.

::: since 4.0.4074
Un **Nivel de transmisión** modificado surte efecto desde **Aplicar**, también en una señal de prueba en curso y sin cortar las conexiones
existentes.
:::

## Nivel de los dos tonos {#emphasis}

A 1200 bit/s por la toma de micrófono, el filtro de algunos equipos atenúa el tono de 2200 Hz más que el de 1200 Hz. En recepción Paxon lo
compensa por sí mismo; los módems antiguos, como los del TCM3105, decodifican mal esas señales. **Realce 2200 Hz** lo contrarresta en
transmisión, de -12 a 12 dB; un valor negativo atenúa 2200 Hz. El más fuerte de los dos tonos conserva el **Nivel de transmisión**; el otro
baja.

1. Transmite con **Calibrar** primero `Mark` (1200 Hz) y después `Space` (2200 Hz) y compara la desviación.
2. Ajusta **Realce 2200 Hz** de modo que sea más o menos igual en ambos.
3. Ajusta después de nuevo el **Nivel de transmisión**.

## Señales de prueba {#test-signals}

**Calibrar**, en la lista de dispositivos, transmite la señal elegida durante un minuto o hasta **Detener**:

- 1200 bit/s: `Mark`, `Space` o la alternancia entre ambos,
- 9600 bit/s: tono alterno o prueba de errores de bit. Los errores de bit los cuenta una estación remota con Paxon NT en la página
  **Recepción**.

::: since 4.0.4070
Con Robust Packet, el tono alterno transmite las ocho portadoras con la misma modulación que los paquetes, para ajustar el ALC.
:::

## Otros parámetros {#settings}

| Ajuste | Significado |
|---|---|
| **Corrección de errores** | FEC de las tramas transmitidas. **ninguna**: AX.25 puro. `FX.25`: bytes de control Reed-Solomon que los receptores antiguos ignoran. `IL2P`: solo decodificable por estaciones IL2P, con o sin CRC. Siempre se reciben las tres. |
| **Canal** | canal izquierdo o derecho de la tarjeta de sonido |
| **TXDELAY** | tiempo desde la activación del transmisor hasta la primera trama, en unidades de 10 ms; 30 son 300 ms |
| **Persistencia**, **Slottime** | acceso al canal por p-persistencia; Slottime en unidades de 10 ms |

## Varios soundmodems en una tarjeta de sonido {#shared}

*Dos equipos de radio*
:   Uno en el **Canal** izquierdo y otro en el derecho, cada uno con su propio PTT, por ejemplo `RTS` y `DTR` del mismo puerto serie.

*1200 y 9600 bit/s en un equipo de radio*
:   Elige en ambos los mismos dispositivos de sonido, los mismos canales y el mismo PTT. Entonces se esperan mutuamente; mientras uno
    transmite, el otro ni transmite ni recibe.

## Solución de problemas {#trouble}

«Dispositivo de sonido … no encontrado»
:   Falta la interfaz o tiene otro nombre tras cambiarla de conector. Vuelve a elegirla.

No hay nivel de recepción
:   Entrada equivocada, o el sistema operativo deniega el acceso al micrófono. El permiso está en «Privacidad y seguridad», tanto en macOS
    como en Windows.

El transmisor no se activa
:   Comprueba el tipo de **PTT** y el puerto. En Linux, `CM108` exige permiso de escritura en `/dev/hidraw*`; un puerto serie, el grupo
    [`dialout`](page:devices#serial-ports).

El transmisor se activa, la estación remota no responde
:   Casi siempre la desviación es excesiva o el TXDELAY demasiado corto. Reduce el **Nivel de transmisión** y aumenta el **TXDELAY**.
