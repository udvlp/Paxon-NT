AXIP lleva las tramas AX.25 directamente en paquetes IP (protocolo 93, RFC 1226), sin UDP y sin puertos. Los routers con NAT casi nunca
reenvían este protocolo; por eso es preferible [AXUDP](page:axudp) si la estación remota lo admite.

## Estaciones remotas adecuadas {#hardware}

| Software de la estación remota | Nota |
|---|---|
| (X)NET | admite también AXUDP |
| LinBPQ y BPQ32 | admiten también AXUDP |
| JNOS | |
| `ax25ipd` en Linux | admite también AXUDP |

Los datos se basan en las descripciones de los programas; no todos se han probado con Paxon NT.

## Requisitos {#needs}

- direcciones IPv4 de ambos lados,
- un trayecto sin NAT, por ejemplo en la propia red o en HAMNET,
- el [permiso](page:axip#rights) para raw sockets.

## Configurar {#setup}

1. Elige **Herramientas › Configuración › Dispositivos**, haz clic en **Añadir** y elige `AXIP`.
2. Introduce **Estación remota** y **Nombre**. Solo puede haber un dispositivo por estación remota, porque se la reconoce únicamente por
   la dirección.
3. Haz clic en **OK** y después en **Aplicar**.

## Permiso {#rights}

| Sistema | Necesario |
|---|---|
| Linux | `CAP_NET_RAW` para `paxon-core` |
| macOS | root; no disponible en Paxon, usa AXUDP |
| Windows | iniciar con «Ejecutar como administrador» y una regla de cortafuegos |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

La capability vale para todos los usuarios del ordenador y hay que volver a ponerla después de cada actualización. Reinicia después Paxon.

Si Paxon funciona [desde el arranque del ordenador](page:without-window#system-service), `setcap` no tiene efecto. En su lugar, abre
`sudo systemctl edit paxon-core.service`, introduce estas líneas y reinicia con `sudo systemctl restart paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

En Windows, AXIP no es posible en ese modo, porque la cuenta `LocalService` no tiene derechos de administrador.

Windows, en un símbolo del sistema con derechos de administrador y con la dirección de la estación remota:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Solución de problemas {#trouble}

«AXIP necesita …»
:   Falta el [permiso](page:axip#rights). A los demás dispositivos no les afecta.

«Otro dispositivo AXIP ya tiene la estación remota …»
:   Dos dispositivos tienen la misma estación remota.

**Listo**, pero no se recibe nada
:   Un router o un cortafuegos del trayecto descarta el protocolo 93. Si es posible, pasa a AXUDP.
