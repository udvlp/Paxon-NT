El indicativo de origen de una trama AX.25 no está autenticado. Una firma PGP demuestra la autoría y la integridad de un texto; el texto
sigue en claro. Paxon no ofrece cifrado, porque no está permitido en la radioafición.

## Configurar GnuPG {#prepare}

Paxon necesita GnuPG 2:

- Linux: paquete `gnupg`, casi siempre ya instalado.
- macOS: `brew install gnupg`.
- Windows: [Gpg4win](https://www.gpg4win.org/). Paxon busca `gpg` en `Program Files\GnuPG\bin` y después, como en los demás sistemas, en
  la ruta de búsqueda.

Un par de claves se genera en Kleopatra (Gpg4win) o con `gpg --quick-gen-key DL1ABC`. Las estaciones que deban comprobar tus firmas
necesitan la clave pública.

## Firmar textos {#sign}

1. En **Archivo › Enviar**, elige el protocolo **Texto**.
2. Ve con **Siguiente** hasta el último paso.
3. Activa **Firmar** y elige la clave en **Clave privada**.
4. Haz clic en **Finalizar**. La frase de contraseña la pide el propio GnuPG.

## Comprobar firmas {#check}

Paxon comprueba los textos firmados al recibirlos y escribe el resultado en la consola:

«La firma es válida.»
:   Texto sin cambios, la firma corresponde a la clave.

«La firma no es válida, el mensaje ha sido modificado.»
:   El texto se ha manipulado o ha cambiado por el camino, por ejemplo por una conversión del juego de caracteres en una BBS.

«Desconocida» con un ID
:   Falta la clave pública del remitente.

**Mostrar resultados simplificados de la comprobación de firmas**, en **Herramientas › Configuración › Avanzado**, abrevia la salida.

## Claves públicas {#keys}

**Añadir automáticamente las claves públicas al anillo de claves**, en la misma página, incorpora las claves públicas recibidas a un
anillo de claves propio; por defecto está desactivado. Paxon no acepta claves secretas.

::: warning
Una clave recibida por radio no demuestra por sí sola la identidad. Compara la huella digital con su titular por otra vía.
:::
