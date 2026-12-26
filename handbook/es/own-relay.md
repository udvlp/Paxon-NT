`paxon-relay` es un programa servidor independiente para el [acceso a través de un relé](page:relay). Une el core y la ventana y reenvía sus
datos cifrados. No guarda nada en el disco y no conoce cuentas de usuario.

## Requisitos {#needs}

- Servidor Linux con systemd, `x86_64` o `aarch64`, accesible desde Internet.
- Nombre DNS y certificado TLS, por ejemplo `relay.example.org`.
- Proxy inverso, por ejemplo Caddy o Apache. El propio relé habla WebSockets sin cifrar.

## Instalar {#install}

El relé tiene versiones propias con las etiquetas `relay-v…` en la [página de versiones](https://github.com/udvlp/Paxon-NT/releases). Descarga
`paxon-relay-<version>-linux-x86_64.tar.gz` o `-aarch64.tar.gz`, comprueba el archivo con `SHA256SUMS.txt` y ejecuta en la carpeta
descomprimida:

```
sudo install -m 755 paxon-relay /usr/local/bin/
sudo install -D -m 644 relay.toml /etc/paxon-relay/relay.toml
sudo install -m 644 paxon-relay.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now paxon-relay
```

El relé escucha en `127.0.0.1:8080` con un usuario propio que se crea al iniciar. Otra dirección se fija en `ExecStart` con
`sudo systemctl edit paxon-relay`; `--listen` en la unidad tiene prioridad sobre `listen` en el archivo.

## Proxy inverso {#proxy}

Caddy:

```
relay.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Apache con los módulos `proxy`, `proxy_http` y `ssl`:

```
<VirtualHost *:443>
    ServerName relay.example.org
    SSLEngine on
    SSLCertificateFile /path/to/fullchain.pem
    SSLCertificateKeyFile /path/to/privkey.pem
    ProxyPass / http://127.0.0.1:8080/ upgrade=websocket timeout=660
</VirtualHost>
```

Sin `timeout=660`, Apache termina las sesiones inactivas tras su `Timeout` general, a menudo 60 segundos.

Pon además `trust_proxy = true` en `/etc/paxon-relay/relay.toml` y reinicia el relé. Los límites por dirección valen entonces para los
clientes y no para el proxy.

## Introducirlo en Paxon {#paxon}

1. En el ordenador de radio, haz clic en **Más** en el diálogo **Accesible desde otros ordenadores**.
2. Introduce `wss://relay.example.org` y haz clic en **Aplicar**. Sin ventana:
   `sudo paxon-core --system --relay wss://relay.example.org`.
3. Da de nuevo los accesos o cambia la dirección del relé en los demás ordenadores, como se describe en
   [Cambiar un acceso](page:manage-access#change).

Las claves y el ID de relé siguen valiendo al cambiar de relé.

## Límites {#limits}

Los valores por defecto figuran como comentario en `relay.toml`. Los más importantes de la sección `[limits]`:

| Clave | Por defecto | Significado |
|---|---|---|
| `sessions_per_core` | 8 | sesiones simultáneas por core |
| `session_bytes_per_second` | 32000 | velocidad por sentido en bytes/s, 0 = sin límite |
| `core_bytes_per_day` | 200000000 | cantidad de datos por core y día (UTC) en bytes, 0 = sin límite |
| `session_idle_ms` | 600000 | fin de una sesión inactiva |
| `cores_per_ip` | 16 | cores por dirección |
| `logins_per_ip` | 30 | conexiones por dirección en 10 minutos |
| `failures_per_ip` | 20 | intentos fallidos por dirección en 10 minutos |

La sección `[push]` se refiere solo a las notificaciones de la aplicación móvil y se deja vacía.

## Supervisión y actualización {#monitoring}

- `https://relay.example.org/health` responde `ok`; la página principal indica la versión.
- `journalctl -u paxon-relay -f` muestra conexiones, sesiones y contadores por hora, pero ni contenidos ni direcciones IP.
  `PAXON_RELAY_LOG=debug` en la unidad añade las conexiones rechazadas.
- Para actualizar, sustituye `/usr/local/bin/paxon-relay` y ejecuta `sudo systemctl restart paxon-relay`. Las sesiones en curso terminan; el
  core y la ventana vuelven a conectarse por sí mismos.

## Solución de problemas {#trouble}

`502 Bad Gateway`
:   El relé no está en marcha o escucha en una dirección distinta de la indicada en el proxy.

La página principal responde, pero el core no se conecta
:   El proxy no deja pasar el upgrade a WebSocket. En Apache hace falta `upgrade=websocket` en `ProxyPass`.

Las sesiones terminan al cabo de un minuto
:   Falta `timeout=660`.

A veces se rechazan ordenadores
:   Sin `trust_proxy = true`, todos los clientes cuentan como una sola dirección y alcanzan juntos los límites.
