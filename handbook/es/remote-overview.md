Si usas Paxon en un solo ordenador, no necesitas esta parte.

Paxon consta de dos programas: el *core* (`paxon-core`) se encarga de los dispositivos y las conexiones, y la *ventana* (`paxon`) los
muestra y recibe lo que escribes. En un solo ordenador, la ventana inicia ella misma el core. En la operación a distancia, el core
funciona en el *ordenador de radio* y la ventana, en otro ordenador, en esta parte el *portátil*.

![El core en el ordenador de radio, la ventana en el portátil](drawing:remote)

## Reparto {#where}

| Función | Lugar |
|---|---|
| Dispositivos, tarjeta de sonido y PTT del soundmodem | ordenador de radio |
| Indicativos, canales, textos, balizas, comandos remotos | ordenador de radio |
| Conexiones, texto de las consolas, monitor | ordenador de radio |
| Base de datos de estaciones, contraseñas, comprobación de firmas PGP | ordenador de radio |
| Carpeta de recepción y archivos incompletos | ordenador de radio |
| Servidores KISS y AGWPE | ordenador de radio |
| Apariencia, idioma de la interfaz, posiciones de las ventanas | portátil |
| Sonidos y notificaciones | portátil |
| Áreas de entrada, separadas para cada ordenador de radio | portátil |
| Claves PGP privadas, firma | portátil |
| Grabación del monitor para Wireshark | portátil |

Los diálogos son los mismos que en el uso local. Por tanto, **Herramientas › Configuración** cambia los ajustes del ordenador de radio,
salvo la apariencia, los sonidos y las notificaciones.

## Caminos al ordenador de radio {#ways}

| Situación | Página |
|---|---|
| Ambos ordenadores en la misma red o accesibles directamente por VPN o HAMNET | [En la red local](page:lan) |
| Ordenador de radio detrás de NAT, sin redirección de puertos | [A través del relé](page:relay) |
| Ordenador sin Paxon instalado, solo con un navegador | [La ventana en el navegador](page:browser) |
| Ordenador de radio sin entorno gráfico | [Servidor y Raspberry Pi](page:server) |
| Relé administrado por ti | [Relé propio](page:own-relay) |

La LAN y el relé no se excluyen: un acceso con dirección y relé usa la dirección si está accesible y, si no, el relé.

## Requisitos {#needs}

- Paxon NT en ambos ordenadores, a ser posible en la misma versión. Sobre las diferencias, véase
  [Versiones](page:manage-access#versions).
- El core funciona en el ordenador de radio aunque allí nadie haya iniciado sesión o no haya ninguna ventana abierta. El modo se fija en
  [Funcionamiento sin ventana](page:without-window).
- Una clave propia para cada ordenador que se conecte.

Linux, macOS y Windows se pueden combinar libremente.

## Seguridad {#security}

Por defecto, el core solo es accesible desde su propio ordenador. Se abre en el diálogo **Accesible desde otros ordenadores**.

- Cada conexión está cifrada de extremo a extremo con la clave del ordenador, también en la LAN y a través del relé.
- Tras cinco intentos fallidos, el core rechaza la dirección en cuestión durante un minuto.
- Una clave bloqueada pierde su validez de inmediato.

::: warning
Una clave da acceso completo: transmitir con tu indicativo, todos los ajustes y leer cualquier archivo al que pueda acceder el core, salvo
los archivos de claves. No hay accesos restringidos.
:::
