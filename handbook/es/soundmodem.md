El soundmodem modula y demodula por software a través de una tarjeta de sonido. HDLC, el acceso al canal y la capa 2 funcionan en Paxon;
no hace falta ni un TNC ni otro programa.

| Modo | Modulación | Uso |
|---|---|---|
| 300 bit/s | AFSK, 1600/1800 Hz | HF |
| 1200 bit/s | AFSK, 1200/2200 Hz | 2 m, APRS |
| 9600 bit/s | FSK según G3RUH | 70 cm |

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

## Nivel de transmisión y desviación {#transmit-level}

En FM, el nivel de transmisión determina la desviación. Valores orientativos son de 3 a 3,5 kHz con AFSK a 1200 bit/s en canalización de
25 kHz y unos 3 kHz a 9600 bit/s; en canalización de 12,5 kHz, menos en proporción. Una desviación excesiva lleva a la limitación en el
modulador y a distorsiones en la estación remota.

Si no puedes medirla, empieza con **Nivel de transmisión** 50 y reduce el nivel hasta que la estación remota confirme justo sin errores;
después sube un poco. En SSB en HF, el ALC no debe actuar.

El compresor, la reducción de ruido y las mejoras de sonido del equipo de radio y del sistema operativo deben estar desactivados.

## Señales de prueba {#test-signals}

**Calibrar**, en la lista de dispositivos, transmite la señal elegida durante un minuto o hasta **Detener**:

- 300 y 1200 bit/s: `Mark`, `Space` o la alternancia entre ambos,
- 9600 bit/s: tono alterno o prueba de errores de bit. Los errores de bit los cuenta una estación remota con Paxon NT en la página
  **Recepción**.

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
