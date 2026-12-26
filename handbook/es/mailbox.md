Paxon reconoce las listas de mensajes de los sistemas de BBS habituales. En ellas se pueden marcar mensajes para leerlos o borrarlos;
Paxon envía los comandos correspondientes.

## Pedir la lista {#list}

Los comandos para listar y leer dependen del software de la BBS:

| BBS | Listar | Leer |
|---|---|---|
| DieBox, OpenBCM, BayBox | `list paxon` | `read paxon 12` |
| FBB, BPQMail | `l` | `r 1234` |

## Marcar mensajes {#mark}

Las líneas de lista reconocidas llevan un punto en el margen. Un clic marca el mensaje para leer y otro quita la marca.

![Una lista en la BBS: dos mensajes marcados para leer y uno para borrar](scene:mailbox-list)

Con el teclado:

1. `F11` coloca el cursor en la última línea de la lista más reciente.
2. `R` o la barra espaciadora marca para leer, `E` para borrar; la misma tecla quita la marca.
3. `Intro` envía los comandos de todos los mensajes marcados.
4. `F11` vuelve al final.

`Ctrl` y `Flecha arriba` o `Flecha abajo` pasa a la lista anterior o siguiente. El menú contextual ofrece las mismas funciones:
**Marcar mensaje para leer**, **Marcar mensaje para borrar** y **Enviar comandos**.

Si un mensaje se puede borrar lo decide la BBS; por lo general, solo los propios.

## Guardar mensajes {#save}

1. Inicia el registro con **Archivo › Guardar**.
2. Pide el mensaje.
3. Termina el registro con **Guardar**.

Paxon reconoce por sí mismo los archivos contenidos en los mensajes, por ejemplo partes 7Plus, véase
[Recibir archivos](page:receive-files) y [7Plus](page:seven-plus).

## Escribir mensajes {#write}

El comando habitual es `s` con el destinatario o el tablón; después, la BBS pide el título. El texto se puede preparar en el área de
entrada con `Ctrl` e `Intro` o enviar desde el [diálogo de envío](page:send-files#text), con comando y fin de mensaje incluidos.

## Inicio de sesión con contraseña {#login}

Paxon responde a las peticiones de contraseña según BayCom, MD5 y DieBox, véase [Contraseñas](page:passwords).

::: tip
Si no aparecen puntos en el margen, Paxon no conoce el formato de la lista. Para añadirlo basta un aviso mediante el enlace al final de
esta página, con algunas líneas de la lista y el nombre del software de la BBS.
:::
