O AXIP transmite tramas AX.25 diretamente em pacotes IP (protocolo 93, RFC 1226), sem UDP e sem portas. Os routers com NAT, na maioria dos
casos, não reencaminham o protocolo; por isso, é preferível o [AXUDP](page:axudp), se a estação remota o suportar.

## Estações remotas adequadas {#hardware}

| Software da estação remota | Nota |
|---|---|
| (X)NET | suporta também AXUDP |
| LinBPQ e BPQ32 | suportam também AXUDP |
| JNOS | |
| `ax25ipd` no Linux | suporta também AXUDP |

Estas indicações baseiam-se nas descrições dos programas; nem todos foram experimentados com o Paxon NT.

## Requisitos {#needs}

- endereços IPv4 dos dois lados,
- um percurso sem NAT, por exemplo na própria rede ou na HAMNET,
- a [permissão](page:axip#rights) para raw sockets.

## Configurar {#setup}

1. Escolha **Ferramentas › Definições › Dispositivos**, clique em **Adicionar** e escolha `AXIP`.
2. Introduza **Estação remota** e **Nome**. Só é possível um dispositivo por estação remota, pois esta é reconhecida unicamente pelo
   endereço.
3. Clique em **OK** e depois em **Aplicar**.

## Permissão {#rights}

| Sistema | Necessário |
|---|---|
| Linux | `CAP_NET_RAW` para `paxon-core` |
| macOS | root; não disponível no Paxon, use AXUDP |
| Windows | arranque com «Executar como administrador» e uma regra de firewall |

Linux:

```
sudo setcap cap_net_raw+ep /usr/bin/paxon-core
```

A capability vale para todos os utilizadores do computador e tem de ser definida de novo após cada atualização. Reinicie depois o Paxon.

Se o Paxon funcionar [desde o arranque do computador](page:without-window#system-service), o `setcap` não tem efeito. Abra em vez disso
`sudo systemctl edit paxon-core.service`, introduza estas linhas e reinicie com `sudo systemctl restart paxon-core.service`:

```
[Service]
CapabilityBoundingSet=CAP_NET_RAW
AmbientCapabilities=CAP_NET_RAW
```

No Windows, o AXIP não é possível neste modo de funcionamento, porque a conta `LocalService` não tem direitos de administrador.

Windows, numa linha de comandos com direitos de administrador e com o endereço da estação remota:

```
netsh advfirewall firewall add rule name="Paxon AXIP" dir=in action=allow protocol=93 remoteip=192.0.2.20
```

## Resolução de problemas {#trouble}

«O AXIP precisa …»
:   Falta a [permissão](page:axip#rights). Os outros dispositivos não são afetados.

«Outro dispositivo AXIP já tem a estação remota …»
:   Dois dispositivos têm a mesma estação remota.

**Pronto**, mas sem receção
:   Um router ou uma firewall no percurso descarta o protocolo 93. Se possível, passe para AXUDP.
