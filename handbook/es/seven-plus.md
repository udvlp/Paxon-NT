7Plus codifica archivos binarios como texto, para poder dejarlos y reenviarlos como mensajes en las BBS. Paxon incluye codificador,
decodificador y corrección de errores; no hace falta ningún programa externo.

## Recibir {#receive}

Lee los mensajes con las partes en cualquier orden, lo mejor es con las [marcas en la lista](page:mailbox#mark). Las partes llevan las
extensiones `.p01`, `.p02`, etc.; un archivo sin dividir, `.7pl`.

Paxon guarda las partes en la carpeta de recepción e indica cuáles faltan. Con la última decodifica el archivo, indica «Archivo 7Plus
decodificado» y borra las partes.

Ambas cosas se pueden desactivar en **Herramientas › Configuración › Archivos**: **Unir las partes automáticamente** y **Borrar las
partes después** (`decode_7plus` y `delete_7plus_parts` en `[files]` de `paxon.toml`).

## Corrección de errores {#damaged}

Cada línea lleva una suma de comprobación. Paxon corrige por sí mismo los errores de caracteres sueltos. Si faltan líneas o no se pueden
corregir, escribe un *informe de errores* (`.err`):

1. Envía el informe de errores como mensaje al remitente del archivo.
2. Con él, el remitente genera un *archivo de corrección* (`.cor`) con las líneas que faltan.
3. Lee el archivo de corrección. Paxon completa las líneas y decodifica el archivo.

Hasta entonces, las partes deben permanecer en la carpeta de recepción. El informe de errores y el archivo de corrección corresponden a
los de 7PLUS 2.25.

## Enviar {#send}

1. En el canal de la BBS, elige **Archivo › Enviar** y el protocolo **7Plus**.
2. Elige el archivo, de 8 MB como máximo.
3. Escribe en el paso siguiente, en **Texto antes**, el comando de envío, por ejemplo `s pictures@dl %n (%p/%q)`, y en **Texto después**,
   el fin de mensaje `^Z`. Así, cada parte es un mensaje propio. Los dos están también en **Plantillas**.
4. Haz clic en **Finalizar**.

La sintaxis del comando de envío depende del software de la BBS.

## Generar un archivo de corrección {#correction}

Si recibes un informe de errores sobre un archivo que has enviado, Paxon genera el archivo de corrección y ofrece enviarlo. Para ello, el
archivo original tiene que seguir en el mismo sitio y sin cambios.

::: tip
En una conexión directa entre dos terminales es preferible Didadit: transfiere en binario, es decir, con menos sobrecarga, y puede
reanudar transferencias.
:::
